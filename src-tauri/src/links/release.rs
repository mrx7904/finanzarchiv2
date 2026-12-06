//! Letting go of what an older reading of a document or of a booking linked, so the rules look again. The owner's
//! links stay.

use jiff::Timestamp;
use rusqlite::{Connection, params};
use serde_json::json;

use super::open::{Payee, words_of};
use super::{
    PAYPAL, RULE_NUMBER, RULE_OWNER, RULE_PAIR, RULE_PAYPAL, forget_question, stored_candidates,
};
use crate::readers::means;

/// A receipt paid from PayPal's balance lets go of the bank booking a rule gave it, and its invoice of the booking
/// a rule gave it: the receipt is the payment. A booking that names the invoice's number stays.
pub(super) fn release_balance(conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE links SET undone_at = ?1 WHERE undone_at IS NULL AND rule NOT IN (?2, ?3)
         AND document_id IN (SELECT v.document_id FROM field_values v JOIN documents d ON d.id = v.document_id AND d.kind = 'receipt'
                             WHERE v.field = ?4 AND v.value = ?5)",
        params![now.to_string(), RULE_OWNER, crate::paid_by::RULE_LINK, means::PAID_FROM, means::BALANCE],
    )?;
    conn.execute(
        "UPDATE links SET undone_at = ?1 WHERE undone_at IS NULL AND rule NOT IN (?2, ?3, ?6)
         AND document_id IN (SELECT p.invoice_id FROM receipts_of p WHERE p.undone_at IS NULL
                             AND EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = p.receipt_id AND v.field = ?4 AND v.value = ?5))",
        params![now.to_string(), RULE_OWNER, crate::paid_by::RULE_LINK, means::PAID_FROM, means::BALANCE, RULE_NUMBER],
    )?;
    Ok(())
}

/// A receipt paid from PayPal's balance looks for no booking, so an open question about it has nothing left to ask.
pub(super) fn forget_the_questions_of_balance_receipts(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "DELETE FROM link_questions WHERE answered_at IS NULL
         AND document_id IN (SELECT v.document_id FROM field_values v WHERE v.field = ?1 AND v.value = ?2)",
        params![means::PAID_FROM, means::BALANCE],
    )?;
    Ok(())
}

/// A link the rule of the one PayPal booking made, to a booking that names where the owner bought.
struct ByPaypal {
    link: i64,
    document: i64,
    document_party: Option<i64>,
    booking: i64,
    booking_party: Option<i64>,
    other_side: Option<String>,
    purpose: String,
}

/// A PayPal booking that names its payee ("Ihr Einkauf bei …") lets go of the document of another sender the rule
/// of the one PayPal booking gave it, and the other document of its pair of that booking. Only what that rule made
/// is let go.
pub(super) fn release_named(conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
    let linked: Vec<ByPaypal> = conn
        .prepare(
            "SELECT l.id, d.id, d.party_id, b.id, b.party_id, b.other_side, b.purpose FROM links l
             JOIN documents d ON d.id = l.document_id JOIN bookings b ON b.id = l.booking_id
             WHERE l.undone_at IS NULL AND l.rule = ?1 AND b.purpose LIKE '%Ihr Einkauf bei%' ORDER BY l.id",
        )?
        .query_map([RULE_PAYPAL], |row| {
            Ok(ByPaypal {
                link: row.get(0)?,
                document: row.get(1)?,
                document_party: row.get(2)?,
                booking: row.get(3)?,
                booking_party: row.get(4)?,
                other_side: row.get(5)?,
                purpose: row.get(6)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    for one in linked {
        if one.names_its_own_document(conn)? {
            continue;
        }
        conn.execute(
            "UPDATE links SET undone_at = ?2 WHERE id = ?1",
            params![one.link, now.to_string()],
        )?;
        // The other document of its pair took the booking from it, not from the booking's own words.
        conn.execute(
            "UPDATE links SET undone_at = ?3 WHERE undone_at IS NULL AND booking_id = ?2 AND rule IN (?4, ?5)
             AND document_id IN (SELECT invoice_id FROM receipts_of WHERE receipt_id = ?1 AND undone_at IS NULL
                                 UNION SELECT receipt_id FROM receipts_of WHERE invoice_id = ?1 AND undone_at IS NULL)",
            params![one.document, one.booking, now.to_string(), RULE_PAIR, crate::payments::RULE_LINK],
        )?;
    }
    Ok(())
}

impl ByPaypal {
    /// Whether the link stays: the booking is none of PayPal or names no payee, or the payee is the document's. A
    /// document that names no sender cannot be told from the payee and keeps its link.
    fn names_its_own_document(&self, conn: &Connection) -> rusqlite::Result<bool> {
        let text = format!(
            "{} {}",
            self.other_side.as_deref().unwrap_or_default(),
            self.purpose
        );
        if !text.to_lowercase().contains(PAYPAL) {
            return Ok(true);
        }
        let Some(bought_at) = crate::parties::bought_at(&self.purpose) else {
            return Ok(true);
        };
        let sender = crate::checks::chosen_of(conn, self.document)?
            .get("sender")
            .map(|seen| seen.value.clone())
            .unwrap_or_default();
        let payee = Payee {
            party: self.document_party,
            sender: &sender,
            words: &words_of(&sender),
        };
        Ok((sender.is_empty() && self.document_party.is_none())
            || payee.is_named_by(self.booking_party, &bought_at))
    }
}

/// A booking a rule linked is no candidate of another document's open question any more: the question loses it,
/// and goes when nothing is left to ask about.
pub(super) fn forget_candidate(conn: &Connection, booking: i64) -> rusqlite::Result<()> {
    let open: Vec<(i64, String)> = conn
        .prepare("SELECT document_id, candidates FROM link_questions WHERE answered_at IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (document, candidates) in open {
        let ids = stored_candidates(&candidates);
        if !ids.contains(&booking) {
            continue;
        }
        let left: Vec<i64> = ids.into_iter().filter(|id| *id != booking).collect();
        if left.is_empty() {
            forget_question(conn, document)?;
        } else {
            conn.execute(
                "UPDATE link_questions SET candidates = ?2 WHERE document_id = ?1 AND answered_at IS NULL",
                params![document, json!(left).to_string()],
            )?;
        }
    }
    Ok(())
}
