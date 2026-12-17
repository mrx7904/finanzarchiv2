//! Correcting a value and the kind at the document, not only by answering a question in "Prüfen". A corrected
//! value is a value of the owner, as an answer in "Prüfen" is: the values the readers read stay, the owner's wins,
//! and "Rückgängig" removes it so the read value counts again.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use crate::checks;
use crate::documents::kind_of;
use crate::kinds::Kind;
use crate::readers::model::{Form, fields_of};
use crate::review::{AnswerError, Refused};

/// The fields a document of its kind has, as the readers know them: `(field, form)`.
pub fn fields(conn: &Connection, document: i64) -> rusqlite::Result<Vec<(&'static str, Form)>> {
    let kind = kind_of(conn, document)?;
    Ok(fields_of(kind)
        .iter()
        .map(|field| (field.name, field.form))
        .collect())
}

/// The text is parsed as in "Prüfen". Returns the state after the checks, "filed" or "waiting".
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
        .find(|known| known.name == field)
        .map(|known| known.form)
        .ok_or_else(|| Refused::Value("Diesen Wert hat ein Dokument dieser Art nicht.".into()))?;
    let (printed, value) = crate::review::typed(form, text)?;
    let tx = crate::archive::atomic(conn)?;
    let owners = crate::review::OwnersValue::said(field, &printed, &value);
    crate::review::store_owner(&tx, document, &owners, now)?;
    let state = Changed {
        document,
        kind,
        field,
    }
    .follow(&tx, now)?;
    tx.commit()?;
    Ok(state)
}

/// "Rückgängig" of a correction: the read value counts again. Returns the state after the checks.
pub fn undo(
    conn: &Connection,
    document: i64,
    field: &str,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let kind = kind_of(conn, document)?;
    let tx = crate::archive::atomic(conn)?;
    let gone = tx.execute(
        "DELETE FROM field_values WHERE document_id = ?1 AND field = ?2 AND reader = 'owner'",
        params![document, field],
    )?;
    if gone == 0 {
        return Err(Refused::Value("Diesen Wert hast du nicht geändert.".into()).into());
    }
    let state = Changed {
        document,
        kind,
        field,
    }
    .follow(&tx, now)?;
    tx.commit()?;
    Ok(state)
}

/// The value of the owner for a field of a document that was set or taken away.
struct Changed<'a> {
    document: i64,
    kind: Kind,
    field: &'a str,
}

impl Changed<'_> {
    /// What a changed value draws after it: the links are held against the new amount, a new sender is the party
    /// anew, and the checks decide again. Returns the state after the checks.
    fn follow(&self, conn: &Connection, now: Timestamp) -> rusqlite::Result<String> {
        if self.is_the_linked_amount()
            && let Some(cents) = linked_amount(conn, self.document, self.kind)?
        {
            hold_links(conn, self.document, cents, now)?;
        }
        if matches!(self.field, "sender" | "employer") {
            // `parties::assign` fills only an empty party.
            conn.execute(
                "UPDATE documents SET party_id = NULL WHERE id = ?1",
                [self.document],
            )?;
            crate::parties::assign(conn, now)?;
        }
        state_after_checks(conn, self.document, now)
    }

    /// Whether the field is the amount a link of the document is held against: the gross of an invoice or a
    /// receipt, the payout or the Netto of a payslip.
    fn is_the_linked_amount(&self) -> bool {
        if self.kind == Kind::Payslip {
            matches!(self.field, "auszahlung" | "netto")
        } else {
            self.field == "gross"
        }
    }
}

/// The amount the links of the document are held against as it stands: for a payslip its payout, else its Netto,
/// as the rules link it (`links::find`).
fn linked_amount(conn: &Connection, document: i64, kind: Kind) -> rusqlite::Result<Option<i64>> {
    let chosen = checks::chosen_of(conn, document)?;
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

/// A link that no longer fits the amount is released, so the rules look again: they link the document to the booking
/// that fits, or ask which one it is. A link holds against its own part of the booking, so an invoice paid
/// together with others keeps it. The document's question, also one the owner answered, goes with a released link:
/// else the rules would not look at the document at all.
fn hold_links(
    conn: &Connection,
    document: i64,
    cents: i64,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let mut released = conn.execute(
        // The owner's share of an invoice another person paid is a part by design and stays. So are the parts of an
        // invoice paid in two or three, which hold together, below.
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

/// "Art ändern …": the readers of the new kind read the document again, the owner's values stay. A statement with
/// bookings keeps its kind: its bookings are the bank's word. Returns the state after the checks.
pub fn change_kind(
    conn: &Connection,
    document: i64,
    kind: Kind,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let tx = crate::archive::atomic(conn)?;
    let state = change_kind_within(&tx, document, kind, now)?;
    tx.commit()?;
    Ok(state)
}

/// "Art ändern …" of several documents, in one transaction. A document refused keeps its kind and the others change.
/// Answers the reason of each refused one, in the order given.
pub fn change_kinds(
    conn: &Connection,
    documents: &[i64],
    kind: Kind,
    now: Timestamp,
) -> Result<Vec<String>, AnswerError> {
    let tx = crate::archive::atomic(conn)?;
    let mut refused = Vec::new();
    for &document in documents {
        match change_kind_within(&tx, document, kind, now) {
            Ok(_) => {}
            Err(AnswerError::Refused(reason)) => refused.push(reason.to_string()),
            Err(fault) => return Err(fault),
        }
    }
    tx.commit()?;
    Ok(refused)
}

/// What the window says after "Art ändern …" of `count` documents: nothing when all changed, the reason when one was
/// refused, else how many stayed and the reason of the last.
pub fn kinds_unchanged(refused: &[String], count: usize) -> Option<String> {
    match refused {
        [] => None,
        [one] => Some(one.clone()),
        [.., last] => Some(format!(
            "{} von {count} blieben, wie sie waren. {last}",
            refused.len()
        )),
    }
}

/// A refusal comes before anything is written, so `change_kinds` can go on with the next document.
fn change_kind_within(
    conn: &Connection,
    document: i64,
    kind: Kind,
    now: Timestamp,
) -> Result<String, AnswerError> {
    let before = kind_of(conn, document)?;
    if before == kind {
        // Nothing to read or check again, so nothing is written.
        return conn
            .query_row(
                "SELECT state FROM documents WHERE id = ?1",
                [document],
                |row| row.get(0),
            )
            .map_err(Into::into);
    }
    if before == Kind::Statement && has_bookings(conn, document)? {
        return Err(Refused::Value(
            "Ein Kontoauszug mit Buchungen behält seine Art. Lösche ihn mit „Löschen …“.".into(),
        )
        .into());
    }
    crate::documents::set_kind(conn, document, kind, &["owner"])?;
    crate::readers::read_document(conn, document, kind, now)?;
    Ok(state_after_checks(conn, document, now)?)
}

fn has_bookings(conn: &Connection, statement_document: i64) -> rusqlite::Result<bool> {
    let bookings: i64 = conn.query_row(
        "SELECT count(*) FROM bookings b JOIN statements s ON s.id = b.statement_id WHERE s.document_id = ?1",
        [statement_document],
        |row| row.get(0),
    )?;
    Ok(bookings > 0)
}

fn state_after_checks(
    conn: &Connection,
    document: i64,
    now: Timestamp,
) -> rusqlite::Result<String> {
    Ok(crate::review::state_of(&checks::decide(conn, document, now)?).to_owned())
}

/// The key of the first question a waiting document is asked in "Prüfen", for "Zur Frage".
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
    for crate::review::WaitingGroup { key, .. } in crate::review::groups(conn)? {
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
