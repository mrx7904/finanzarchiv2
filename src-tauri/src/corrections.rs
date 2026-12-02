//! Correcting a value and the kind at the document (#61), not only by answering a question in "Prüfen". A corrected
//! value is a value of the owner (FA-15), as an answer in "Prüfen" is: the values the readers read stay, the owner's
//! wins, and "Rückgängig" removes it so the read value counts again. The document then goes through the checks, is
//! named by its template unless the owner named it, and a link to a booking is held against the new amount.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use crate::checks;
use crate::kinds::Kind;
use crate::readers::model::{Form, fields_of};
use crate::review::{AnswerError, Refused};

/// The fields a document of its kind has, as the readers know them: `(field, form)`.
pub fn fields(conn: &Connection, document: i64) -> rusqlite::Result<Vec<(&'static str, Form)>> {
    let kind = kind_of(conn, document)?;
    Ok(fields_of(kind)
        .iter()
        .map(|(name, _, form)| (*name, *form))
        .collect())
}

fn kind_of(conn: &Connection, document: i64) -> rusqlite::Result<Kind> {
    conn.query_row(
        "SELECT kind FROM documents WHERE id = ?1",
        [document],
        |row| row.get::<_, String>(0),
    )
    .map(|code| Kind::from_code(&code))
}

/// Whether a correction of the field changes the amount a link of the document is held against:
/// the gross of an invoice or a receipt, the payout or the Netto of a payslip (#137).
fn linked_field(kind: Kind, field: &str) -> bool {
    if kind == Kind::Payslip {
        matches!(field, "auszahlung" | "netto")
    } else {
        field == "gross"
    }
}

/// The amount the links of the document are held against as it stands: for a payslip its payout,
/// else its Netto, as the rules link it (`links::find`).
fn linked_amount(conn: &Connection, document: i64, kind: Kind) -> rusqlite::Result<Option<i64>> {
    let chosen = checks::chosen(&checks::values(conn, document)?);
    let cents = |field: &str| {
        chosen
            .get(field)
            .and_then(|seen| seen.value.parse::<i64>().ok())
    };
    Ok(if kind == Kind::Payslip {
        cents("auszahlung").or_else(|| cents("netto"))
    } else {
        cents("gross")
    })
}

/// The value the owner typed for a field of the document, parsed as in "Prüfen". Returns the state after the checks,
/// "filed" or "waiting".
pub fn correct(
    conn: &Connection,
    document: i64,
    field: &str,
    text: &str,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let kind = kind_of(conn, document)?;
    let form = fields_of(kind)
        .iter()
        .find(|(name, _, _)| *name == field)
        .map(|(_, _, form)| *form)
        .ok_or_else(|| Refused::Value("Diesen Wert hat ein Dokument dieser Art nicht.".into()))?;
    let (printed, value) = crate::review::typed(form, text)?;
    let tx = conn.unchecked_transaction()?;
    crate::review::store_owner(&tx, document, field, &printed, &value, None, now)?;
    if linked_field(kind, field)
        && let Some(cents) = linked_amount(&tx, document, kind)?
    {
        hold_links(&tx, document, cents, now)?;
    }
    // A corrected sender is the document's party anew (#137): `parties::assign` fills only an empty one.
    if matches!(field, "sender" | "employer") {
        tx.execute(
            "UPDATE documents SET party_id = NULL WHERE id = ?1",
            [document],
        )?;
        crate::parties::assign(&tx, now)?;
    }
    let state = decide(&tx, document, now)?;
    tx.commit()?;
    Ok(state)
}

/// "Rückgängig" of a correction: the owner's value goes, the read value counts again.
pub fn undo(
    conn: &Connection,
    document: i64,
    field: &str,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let kind = kind_of(conn, document)?;
    let tx = conn.unchecked_transaction()?;
    let gone = tx.execute(
        "DELETE FROM field_values WHERE document_id = ?1 AND field = ?2 AND reader = 'owner'",
        params![document, field],
    )?;
    if gone == 0 {
        return Err(Refused::Value("Diesen Wert hast du nicht geändert.".into()).into());
    }
    if linked_field(kind, field)
        && let Some(cents) = linked_amount(&tx, document, kind)?
    {
        hold_links(&tx, document, cents, now)?;
    }
    if matches!(field, "sender" | "employer") {
        tx.execute(
            "UPDATE documents SET party_id = NULL WHERE id = ?1",
            [document],
        )?;
        crate::parties::assign(&tx, now)?;
    }
    let state = decide(&tx, document, now)?;
    tx.commit()?;
    Ok(state)
}

/// "Art ändern …": the document becomes the kind, the readers of that kind read it again, the owner's values stay,
/// and it is checked again. A statement with bookings keeps its kind: its bookings are the bank's word.
pub fn change_kind(
    conn: &Connection,
    document: i64,
    kind: Kind,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let before = kind_of(conn, document)?;
    if before == kind {
        return decide(conn, document, now).map_err(Into::into);
    }
    if before == Kind::Statement {
        let bookings: i64 = conn.query_row(
            "SELECT count(*) FROM bookings b JOIN statements s ON s.id = b.statement_id WHERE s.document_id = ?1",
            [document],
            |row| row.get(0),
        )?;
        if bookings > 0 {
            return Err(Refused::Value(
                "Ein Kontoauszug mit Buchungen behält seine Art. Lösche ihn mit „Löschen …“."
                    .into(),
            )
            .into());
        }
    }
    let tx = conn.unchecked_transaction()?;
    crate::documents::set_kind(&tx, document, kind, &["owner"])?;
    crate::readers::read_document(&tx, document, kind, now)?;
    let state = decide(&tx, document, now)?;
    tx.commit()?;
    Ok(state)
}

/// A link that no longer fits the amount is released, so the rules look again: they link the document to the booking
/// that fits, or ask which one it is. A link holds against its own part of the booking (#137), so an invoice paid
/// together with others keeps it. The document's question, also one the owner answered, goes with a released link, so
/// the rules look at it at all; then they look.
fn hold_links(
    conn: &Connection,
    document: i64,
    cents: i64,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let mut released = conn.execute(
        // The owner's share of an invoice another person paid is a part by design (#166) and stays. So are the parts
        // of an invoice paid in two or three (#167), which hold together, below.
        "UPDATE links SET undone_at = ?3 WHERE document_id = ?1 AND undone_at IS NULL AND abs(cents) <> abs(?2) AND rule NOT IN (?4, ?5)",
        params![document, cents, now.to_string(), crate::paid_by::RULE_LINK, crate::links::RULE_PARTS],
    )?;
    released += conn.execute(
        "UPDATE links SET undone_at = ?3 WHERE document_id = ?1 AND undone_at IS NULL AND rule = ?4
         AND (SELECT sum(abs(p.cents)) FROM links p WHERE p.document_id = ?1 AND p.undone_at IS NULL AND p.rule = ?4) <> abs(?2)",
        params![document, cents, now.to_string(), crate::links::RULE_PARTS],
    )?;
    if released > 0 {
        conn.execute(
            "DELETE FROM link_questions WHERE document_id = ?1",
            [document],
        )?;
        crate::links::find(conn, now)?;
    }
    Ok(())
}

fn decide(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<String> {
    let verdict = checks::decide(conn, document, now)?;
    // A filed document is named in `decide`; a waiting one keeps the name it had.
    Ok(if verdict.filed() {
        "filed".into()
    } else {
        "waiting".into()
    })
}

/// The first question a waiting document is asked in "Prüfen", as its key, for "Zur Frage".
pub fn first_question(conn: &Connection, document: i64) -> rusqlite::Result<Option<String>> {
    let state: Option<String> = conn
        .query_row(
            "SELECT state FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    if state.as_deref() != Some("waiting") {
        return Ok(None);
    }
    for (key, _) in crate::review::groups(conn)? {
        if crate::review::questions(conn, &key)?
            .iter()
            .any(|question| question.document == document)
        {
            return Ok(Some(key));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests;
