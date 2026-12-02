//! Payments over PayPal (#32, FA-36). A PayPal mail stands for the payment until the seller's
//! invoice comes: same amount, within 10 days, the seller's name or the order number. Then it is
//! that invoice's receipt (`receipts_of`), and the booking it was linked to belongs to the invoice
//! as well. Two mails of one payment, the same transaction code, are one.

use std::path::Path;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::readers::paypal::VIA;

pub const RULE_PAIR: &str = "receipt.seller-invoice:1";
pub const RULE_LINK: &str = "link.receipt:1";
/// A receipt and an invoice with the same invoice number and gross (#156).
pub const RULE_SAME_NUMBER: &str = "receipt.same-number:1";
/// The days between the payment and the seller's invoice, either way.
pub const DAYS: i64 = 10;

/// The value of a field that counts (#150): the owner's above the readers', as the checks choose it.
/// Before, the first stored reading was taken, also one the owner had corrected.
fn value(conn: &Connection, document: i64, field: &str) -> rusqlite::Result<Option<String>> {
    Ok(
        crate::checks::chosen(&crate::checks::values(conn, document)?)
            .get(field)
            .map(|seen| seen.value.clone()),
    )
}

fn day(text: Option<String>) -> Option<Date> {
    text?.parse().ok()
}

/// The documents of PayPal payments.
fn paypal_documents(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT DISTINCT document_id FROM field_values WHERE field = ?1 AND value = 'PayPal' ORDER BY document_id",
    )?
    .query_map([VIA], |row| row.get(0))?
    .collect()
}

/// The least length of a folded name found inside another (#150): "hm" (H&M) is no part of "schmidt".
const CONTAINED_LEAST: usize = 4;

fn names_match(payee: &str, sender: &str) -> bool {
    let (payee, sender) = (crate::parties::fold(payee), crate::parties::fold(sender));
    if payee.is_empty() || sender.is_empty() {
        return false;
    }
    let (short, long) = if payee.len() <= sender.len() {
        (&payee, &sender)
    } else {
        (&sender, &payee)
    };
    short == long || (short.chars().count() >= CONTAINED_LEAST && long.contains(short.as_str()))
}

/// Pairs every PayPal mail without its seller's invoice to the one invoice that fits. Returns how
/// many pairs it made.
pub fn pair(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let mut made = 0;
    for receipt in paypal_documents(conn)? {
        let paired: bool = conn
            .query_row(
                "SELECT 1 FROM receipts_of WHERE receipt_id = ?1",
                [receipt],
                |_| Ok(()),
            )
            .optional()?
            .is_some();
        if paired {
            continue;
        }
        let (Some(gross), Some(paid)) = (
            value(conn, receipt, "gross")?,
            day(value(conn, receipt, "invoice_date")?),
        ) else {
            continue;
        };
        let payee = value(conn, receipt, "sender")?.unwrap_or_default();
        let order = value(conn, receipt, "order_number")?;
        // An invoice paired with another payment already is not offered again (#150): two payments of one amount to
        // one seller made one invoice the receipt of both.
        let invoices: Vec<i64> = conn
            .prepare(
                "SELECT DISTINCT v.document_id FROM field_values v JOIN documents d ON d.id = v.document_id
                 WHERE v.field = 'gross' AND v.value = ?1 AND d.kind = 'invoice' AND d.id <> ?2
                 AND NOT EXISTS (SELECT 1 FROM field_values p WHERE p.document_id = d.id AND p.field = ?3)
                 AND NOT EXISTS (SELECT 1 FROM receipts_of r WHERE r.invoice_id = d.id AND r.undone_at IS NULL)",
            )?
            .query_map(params![gross, receipt, VIA], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut fitting = Vec::new();
        for invoice in invoices {
            // Its gross as it counts now, not only as some reader read it.
            if value(conn, invoice, "gross")?.as_deref() != Some(gross.as_str()) {
                continue;
            }
            let Some(issued) = day(value(conn, invoice, "invoice_date")?) else {
                continue;
            };
            if (issued - paid).get_days().abs() > DAYS as i32 {
                continue;
            }
            let sender = value(conn, invoice, "sender")?.unwrap_or_default();
            let numbered = match &order {
                Some(order) => {
                    let numbers = [
                        value(conn, invoice, "order_number")?,
                        value(conn, invoice, "invoice_number")?,
                    ];
                    numbers.iter().flatten().any(|number| number == order)
                }
                None => false,
            };
            if numbered || names_match(&payee, &sender) {
                fitting.push(invoice);
            }
        }
        let [invoice] = fitting[..] else {
            continue;
        };
        conn.execute(
            "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, ?3, ?4)",
            params![receipt, invoice, RULE_PAIR, now.to_string()],
        )?;
        made += 1;
    }
    share_bookings(conn, now)?;
    Ok(made)
}

/// A receipt that names the number of an invoice of its gross is that invoice's receipt (#156): a
/// shop sends both with one invoice number. Returns how many were paired.
pub fn pair_by_number(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let found: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT r.id, i.id FROM documents r JOIN documents i ON i.kind = 'invoice' AND i.id <> r.id
             JOIN field_values rn ON rn.document_id = r.id AND rn.field = 'invoice_number'
             JOIN field_values inn ON inn.document_id = i.id AND inn.field = 'invoice_number' AND inn.value = rn.value
             WHERE r.kind = 'receipt'
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.receipt_id = r.id)
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.invoice_id = i.id AND p.undone_at IS NULL)
             GROUP BY r.id, i.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut made = 0;
    let mut taken: Vec<i64> = Vec::new();
    for (receipt, invoice) in found {
        // The number as it counts, and the same gross, each once.
        let number = value(conn, receipt, "invoice_number")?;
        if taken.contains(&receipt)
            || taken.contains(&invoice)
            || number.is_none()
            || number != value(conn, invoice, "invoice_number")?
            || value(conn, receipt, "gross")?.is_none()
            || value(conn, receipt, "gross")? != value(conn, invoice, "gross")?
        {
            continue;
        }
        conn.execute(
            "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, ?3, ?4)",
            params![receipt, invoice, RULE_SAME_NUMBER, now.to_string()],
        )?;
        taken.extend([receipt, invoice]);
        made += 1;
    }
    Ok(made)
}

/// The booking a paired PayPal mail is linked to paid its invoice as well, also when the mail was
/// linked only after it was paired (#150): at every pass, an invoice of a pair without a link takes
/// its receipt's booking.
fn share_bookings(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let pairs: Vec<(i64, i64, i64, i64)> = conn
        .prepare(
            "SELECT r.receipt_id, r.invoice_id, l.booking_id, l.cents FROM receipts_of r
             JOIN links l ON l.document_id = r.receipt_id AND l.undone_at IS NULL
             WHERE r.undone_at IS NULL
             AND NOT EXISTS (SELECT 1 FROM links i WHERE i.document_id = r.invoice_id AND i.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = r.invoice_id AND q.answered_at IS NOT NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (receipt, invoice, booking, cents) in &pairs {
        conn.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![invoice, booking, cents, RULE_LINK, json!({ "receipt": receipt }).to_string(), now.to_string()],
        )?;
        // Its open question is answered by the link (#151).
        conn.execute(
            "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
            [invoice],
        )?;
    }
    Ok(pairs.len())
}

/// The receipt and the invoice a document is part of, for the window: the other document and
/// whether this one is the receipt.
pub fn pair_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<(i64, bool)>> {
    conn.query_row(
        "SELECT CASE WHEN receipt_id = ?1 THEN invoice_id ELSE receipt_id END, receipt_id = ?1
         FROM receipts_of WHERE (receipt_id = ?1 OR invoice_id = ?1) AND undone_at IS NULL LIMIT 1",
        [document],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

/// The pair of every document at once, as `pair_of` gives it for one: the other document and whether the document is
/// the receipt. One query for the whole list of Dokumente instead of one per row (#60).
pub fn pairs(conn: &Connection) -> rusqlite::Result<std::collections::HashMap<i64, (i64, bool)>> {
    let mut found = std::collections::HashMap::new();
    let rows: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT receipt_id, invoice_id FROM receipts_of WHERE undone_at IS NULL ORDER BY rowid",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (receipt, invoice) in rows {
        found.entry(receipt).or_insert((invoice, true));
        found.entry(invoice).or_insert((receipt, false));
    }
    Ok(found)
}

/// Two mails of one PayPal payment are one: of the documents with the same transaction code, the
/// first stays and the others go to the Papierkorb, unless the owner did something with them.
/// The one that stays is decided again. Returns how many went.
pub fn merge_twins(conn: &Connection, root: &Path, now: Timestamp) -> rusqlite::Result<usize> {
    let groups: Vec<(String, String)> = conn
        .prepare(
            "SELECT n.value, group_concat(n.document_id) FROM field_values n
             WHERE n.field = 'invoice_number' AND n.document_id IN (SELECT document_id FROM field_values WHERE field = ?1 AND value = 'PayPal')
             GROUP BY n.value HAVING count(DISTINCT n.document_id) > 1",
        )?
        .query_map([VIA], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut gone = 0;
    for (_, ids) in groups {
        let mut ids: Vec<i64> = ids.split(',').filter_map(|id| id.parse().ok()).collect();
        ids.sort_unstable();
        ids.dedup();
        let Some((&keep, twins)) = ids.split_first() else {
            continue;
        };
        for twin in twins {
            // The owner's work on a twin keeps it (#150): a value, a name, a link or a tax assignment of the owner.
            let touched: bool = conn.query_row(
                "SELECT EXISTS (SELECT 1 FROM field_values WHERE document_id = ?1 AND reader = 'owner')
                     OR EXISTS (SELECT 1 FROM documents WHERE id = ?1 AND name_by_owner = 1)
                     OR EXISTS (SELECT 1 FROM links WHERE document_id = ?1 AND rule = ?2 AND undone_at IS NULL)
                     OR EXISTS (SELECT 1 FROM tax_assignments WHERE document_id = ?1)",
                params![twin, crate::links::RULE_OWNER],
                |row| row.get(0),
            )?;
            if !touched && crate::documents::delete(conn, root, *twin).is_ok() {
                gone += 1;
            }
        }
        let waiting: bool = conn
            .query_row(
                "SELECT state = 'waiting' FROM documents WHERE id = ?1",
                [keep],
                |row| row.get(0),
            )
            .optional()?
            .unwrap_or(false);
        if waiting {
            crate::checks::decide(conn, keep, now)?;
        }
    }
    Ok(gone)
}

/// The waiting PayPal mails are decided again once their reader read them (#32), a held one is
/// left. Returns how many were filed.
pub fn recheck(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let waiting: Vec<i64> = conn
        .prepare(
            "SELECT d.id FROM documents d WHERE d.state = 'waiting'
             AND EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = ?1 AND v.value = 'PayPal')
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = 'hold' AND v.value = '1')
             AND NOT EXISTS (SELECT 1 FROM intake_jobs j WHERE j.document_id = d.id AND j.stage NOT IN ('filed', 'waiting', 'failed'))",
        )?
        .query_map([VIA], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut filed = 0;
    for document in waiting {
        if crate::checks::decide(conn, document, now)?.filed() {
            filed += 1;
        }
    }
    Ok(filed)
}

#[cfg(test)]
mod tests;
