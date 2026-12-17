//! The question which booking paid a document, the owner's answer and "Rückgängig".

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use super::{Link, RULE_OWNER, day, parameters, stored_candidates};
use crate::kinds::Kind;
use crate::readers::means;

/// A booking asked about: id, day, amount in cents, other side.
pub type Candidate = (i64, String, i64, Option<String>);

/// The owner's answer to a link question: the booking that paid it, or none.
pub fn answer(
    conn: &Connection,
    document: i64,
    booking: Option<i64>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let tx = crate::archive::atomic(conn)?;
    let linked_so: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM links WHERE document_id = ?1 AND booking_id IS ?2 AND undone_at IS NULL)",
        params![document, booking],
        |row| row.get(0),
    )?;
    if linked_so {
        return Ok(());
    }
    // A document linked meanwhile, or a booking that no longer counts, is linked no more: the question was a
    // snapshot, and a document would stand with two live links.
    let free: bool = tx.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM links WHERE document_id = ?1 AND undone_at IS NULL)",
        [document],
        |row| row.get(0),
    )?;
    let booking = match booking {
        Some(offered) if !counts(&tx, offered)? => {
            let Some(twin) = twin_of(&tx, offered)? else {
                // A candidate that went is no answer: the question goes so the rules look again, rather than
                // reading as "unpaid".
                tx.execute(
                    "DELETE FROM link_questions WHERE document_id = ?1",
                    [document],
                )?;
                return tx.commit();
            };
            Some(twin)
        }
        other => other,
    };
    if let Some(booking) = booking.filter(|_| free)
        && counts(&tx, booking)?
    {
        Link {
            document,
            booking,
            cents: cents_taken(&tx, document, booking)?,
            rule: RULE_OWNER,
            inputs: json!({ "chosen": booking }),
        }
        .store(&tx, now)?;
    }
    tx.execute(
        "UPDATE link_questions SET answered_at = ?2 WHERE document_id = ?1",
        params![document, now.to_string()],
    )?;
    tx.commit()
}

fn counts(conn: &Connection, booking: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM bookings WHERE id = ?1 AND replaced_by IS NULL)",
        [booking],
        |row| row.get(0),
    )
}

/// The booking of a newer statement a candidate gave way to since it was offered.
fn twin_of(conn: &Connection, booking: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT replaced_by FROM bookings WHERE id = ?1 AND replaced_by <> id",
        [booking],
        |row| row.get(0),
    )
    .optional()
}

/// What a document takes of the booking the owner chose: the whole of it, but of a settlement of a credit card,
/// which holds several purchases, its own amount.
fn cents_taken(conn: &Connection, document: i64, booking: i64) -> rusqlite::Result<i64> {
    let (cents, purpose, other_side): (i64, String, Option<String>) = conn.query_row(
        "SELECT amount_cents, purpose, other_side FROM bookings WHERE id = ?1",
        [booking],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    let settlement =
        crate::parties::card_settlement(&format!("{} {purpose}", other_side.unwrap_or_default()));
    Ok(match amount_of(conn, document)? {
        Some(own) if settlement && own.abs() < cents.abs() => own,
        _ => cents,
    })
}

/// None when the document is not asked about.
pub fn question(conn: &Connection, document: i64) -> rusqlite::Result<Option<Vec<Candidate>>> {
    let candidates: Option<String> = conn
        .query_row(
            "SELECT candidates FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    let Some(candidates) = candidates else {
        return Ok(None);
    };
    let mut found = Vec::new();
    for id in stored_candidates(&candidates) {
        if let Some(row) = conn
            .query_row(
                "SELECT id, day, amount_cents, other_side FROM bookings WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?
        {
            found.push(row);
        }
    }
    Ok(Some(found))
}

fn first_candidate(conn: &Connection, document: i64) -> rusqlite::Result<Option<Candidate>> {
    Ok(question(conn, document)?.and_then(|asked| asked.first().cloned()))
}

/// By how many cents the first booking asked about misses the document's amount, none when it is the amount:
/// "Betrag weicht um … ab" in the question.
pub fn difference(conn: &Connection, document: i64) -> rusqlite::Result<Option<i64>> {
    let Some((_, _, booked, _)) = first_candidate(conn, document)? else {
        return Ok(None);
    };
    Ok(amount_of(conn, document)?
        .map(|cents| (booked.abs() - cents.abs()).abs())
        .filter(|difference| *difference != 0))
}

/// The amount a booking of a document has, as the rules look for it: a payslip's payout, else its Netto, money in.
/// The gross of an invoice or a receipt, money out. The gross of a credit note, money in.
fn amount_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<i64>> {
    let kind = crate::documents::kind_of(conn, document)?;
    let chosen = crate::checks::chosen_of(conn, document)?;
    let get = |field: &str| {
        chosen
            .get(field)
            .and_then(|seen| seen.value.parse::<i64>().ok())
    };
    Ok(if kind == Kind::Payslip {
        get("auszahlung").or_else(|| get("netto"))
    } else if kind == Kind::Invoice && chosen.contains_key(means::CREDIT_NOTE) {
        get("gross").map(i64::abs)
    } else {
        get("gross").map(|cents| -cents)
    })
}

/// Why a document's question asks about its first booking, where that is not plain from the amounts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// The settlement of the credit card the invoice names: the document would take its own amount of it.
    Settlement,
    /// A settlement of a credit card for an invoice that names no means of payment: the archive only tries one.
    MaybeSettlement,
    /// A booking of the exact amount this many days before the date of the document.
    Early(i32),
}

/// Whether the first booking asked about is a settlement of a credit card that holds more than the document's
/// amount, or a booking of the amount before the days the rules link in.
pub fn asked_as(conn: &Connection, document: i64) -> rusqlite::Result<Option<Asked>> {
    let Some((booking, booked_on, booked, other_side)) = first_candidate(conn, document)? else {
        return Ok(None);
    };
    let Some(own) = amount_of(conn, document)? else {
        return Ok(None);
    };
    let purpose: String = conn.query_row(
        "SELECT purpose FROM bookings WHERE id = ?1",
        [booking],
        |row| row.get(0),
    )?;
    let text = format!("{} {purpose}", other_side.as_deref().unwrap_or_default());
    if crate::parties::card_settlement(&text) && booked.abs() > own.abs() {
        let names_the_card = crate::checks::chosen_of(conn, document)?
            .get(means::PAID_WITH)
            .is_some_and(|seen| seen.value == means::CREDIT_CARD);
        return Ok(Some(if names_the_card {
            Asked::Settlement
        } else {
            Asked::MaybeSettlement
        }));
    }
    if booked != own {
        return Ok(None);
    }
    let chosen = crate::checks::chosen_of(conn, document)?;
    let dated = chosen.get("invoice_date").and_then(|seen| day(&seen.value));
    Ok(match (dated, day(&booked_on)) {
        (Some(dated), Some(booked_on)) => {
            let before = (dated - booked_on).get_days();
            (i64::from(before) > parameters::DAYS_BEFORE).then_some(Asked::Early(before))
        }
        _ => None,
    })
}

pub fn asked(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare("SELECT document_id FROM link_questions WHERE answered_at IS NULL ORDER BY asked_at, document_id")?
        .query_map([], |row| row.get(0))?
        .collect()
}

/// "Rückgängig": the link is no more, and the document is answered as unpaid, so the rules do not make it again.
/// Returns whether there was a link to undo.
pub fn undo(conn: &Connection, link: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE links SET undone_at = ?2 WHERE id = ?1 AND undone_at IS NULL",
        params![link, now.to_string()],
    )?;
    if changed == 0 {
        return Ok(false);
    }
    let (document, rule): (i64, String) = conn.query_row(
        "SELECT document_id, rule FROM links WHERE id = ?1",
        [link],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    // A transfer taken back from an invoice another person paid only lowers the owner's share: the invoice keeps
    // its payer, and no rule looks at it anyway.
    if rule == crate::paid_by::RULE_LINK {
        return Ok(true);
    }
    conn.execute(
        "INSERT INTO link_questions (document_id, candidates, asked_at, answered_at) VALUES (?1, '[]', ?2, ?2)
             ON CONFLICT (document_id) DO UPDATE SET answered_at = excluded.answered_at",
        params![document, now.to_string()],
    )?;
    Ok(true)
}
