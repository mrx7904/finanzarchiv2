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
/// The owner said in "Prüfen" that a receipt belongs to an invoice of another gross (#163).
pub const RULE_OWNER: &str = "receipt.owner:1";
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

pub(crate) fn names_match(payee: &str, sender: &str) -> bool {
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
/// its receipt's booking. And the other way round (#163): a receipt whose invoice is linked takes
/// that booking, so it never takes next month's of the same amount. Returns the links made.
pub(crate) fn share_bookings(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    // The linked document of a pair, the other one, whether the linked one is the receipt, its booking and its part.
    let pairs: Vec<(i64, i64, bool, i64, i64)> = conn
        .prepare(
            "SELECT l.document_id, p.other, l.document_id = p.receipt_id, l.booking_id, l.cents
             FROM (SELECT receipt_id, receipt_id AS linked, invoice_id AS other FROM receipts_of WHERE undone_at IS NULL AND rule <> ?1
                   UNION ALL
                   SELECT receipt_id, invoice_id AS linked, receipt_id AS other FROM receipts_of WHERE undone_at IS NULL AND rule <> ?1) p
             JOIN links l ON l.document_id = p.linked AND l.undone_at IS NULL AND l.rule <> 'reimbursement'
             WHERE NOT EXISTS (SELECT 1 FROM links i WHERE i.document_id = p.other AND i.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = p.other AND q.answered_at IS NOT NULL)
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = p.other AND v.field = ?2 AND v.value = ?3)
             ORDER BY p.receipt_id, l.id",
        )?
        .query_map(
            params![
                crate::links::RULE_PART_RECEIPT,
                crate::readers::means::PAID_FROM,
                crate::readers::means::BALANCE
            ],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    let mut taken: Vec<i64> = Vec::new();
    for (linked, other, from_receipt, booking, cents) in pairs {
        if taken.contains(&other) {
            continue;
        }
        let (rule, inputs) = if from_receipt {
            (RULE_LINK, json!({ "receipt": linked }))
        } else {
            (crate::links::RULE_PAIR, json!({ "pair": linked }))
        };
        conn.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![other, booking, cents, rule, inputs.to_string(), now.to_string()],
        )?;
        // Its open question is answered by the link (#151).
        conn.execute(
            "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
            [other],
        )?;
        taken.push(other);
    }
    Ok(taken.len() + share_parts(conn, now)?)
}

/// An invoice paid in parts takes the booking of each receipt that is one of its parts (#167), with that receipt's
/// part of the money. A part the owner took back is not made again, and an invoice the owner answered or marked is
/// left alone. Returns the links made.
fn share_parts(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let parts: Vec<(i64, i64, i64, i64)> = conn
        .prepare(
            "SELECT p.invoice_id, p.receipt_id, l.booking_id, l.cents FROM receipts_of p
             JOIN links l ON l.document_id = p.receipt_id AND l.undone_at IS NULL AND l.rule <> 'reimbursement'
             WHERE p.undone_at IS NULL AND p.rule = ?1
             AND NOT EXISTS (SELECT 1 FROM links i WHERE i.document_id = p.invoice_id AND i.booking_id = l.booking_id)
             AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = p.invoice_id AND q.answered_at IS NOT NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_by o WHERE o.document_id = p.invoice_id AND o.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_outside o WHERE o.document_id = p.invoice_id AND o.undone_at IS NULL)
             ORDER BY p.invoice_id, l.id",
        )?
        .query_map([crate::links::RULE_PART_RECEIPT], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    for (invoice, receipt, booking, cents) in &parts {
        conn.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                invoice,
                booking,
                cents,
                crate::links::RULE_PARTS,
                json!({ "receipt": receipt, "part": cents }).to_string(),
                now.to_string()
            ],
        )?;
        conn.execute(
            "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
            [invoice],
        )?;
    }
    Ok(parts.len())
}

/// A receipt that may belong to an invoice of another gross (#163): the receipt, the invoice, and
/// the invoice's day and gross for the question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub receipt: i64,
    pub invoice: i64,
    pub day: String,
    pub cents: i64,
}

/// The receipts asked about in "Prüfen" (#163): a filed receipt without a pair whose payee and day
/// fit a filed invoice of another gross, the two no further apart than a booking asked about lies
/// from its document (`links::near`). A fee, a discount or another currency makes them differ, so
/// the owner says whether they are one payment. Each receipt is asked about one invoice, the
/// nearest in amount, then in days, and each invoice once. Nothing is stored: the question is
/// there as long as its documents say so.
pub fn pair_questions(conn: &Connection) -> rusqlite::Result<Vec<Asked>> {
    // Any reading narrows the choice in one query, the values that count decide below.
    let close: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT DISTINCT r.id, i.id FROM documents r
             JOIN documents i ON i.kind = 'invoice' AND i.state = 'filed' AND i.id <> r.id
             JOIN field_values rg ON rg.document_id = r.id AND rg.field = 'gross'
             JOIN field_values ig ON ig.document_id = i.id AND ig.field = 'gross'
             JOIN field_values rd ON rd.document_id = r.id AND rd.field = 'invoice_date'
             JOIN field_values iv ON iv.document_id = i.id AND iv.field = 'invoice_date'
             WHERE r.kind = 'receipt' AND r.state = 'filed'
             AND rg.value <> ig.value
             AND abs(julianday(rd.value) - julianday(iv.value)) <= ?1
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.receipt_id = r.id)
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.invoice_id = i.id AND p.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM field_values p WHERE p.document_id = i.id AND p.field = ?2)
             ORDER BY r.id, i.id",
        )?
        .query_map(params![DAYS, VIA], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // Per receipt its fitting invoices: how far the amounts and the days lie apart, the invoice, its day and gross.
    let mut fitting: std::collections::BTreeMap<i64, Vec<(i64, i32, i64, String)>> =
        std::collections::BTreeMap::new();
    for (receipt, invoice) in close {
        let (Some(paid), Some(billed)) = (
            value(conn, receipt, "gross")?.and_then(|gross| gross.parse::<i64>().ok()),
            value(conn, invoice, "gross")?.and_then(|gross| gross.parse::<i64>().ok()),
        ) else {
            continue;
        };
        if !crate::links::near(billed, paid) {
            continue;
        }
        let (Some(paid_on), Some(issued)) = (
            day(value(conn, receipt, "invoice_date")?),
            day(value(conn, invoice, "invoice_date")?),
        ) else {
            continue;
        };
        let apart = (issued - paid_on).get_days().abs();
        if apart > DAYS as i32 {
            continue;
        }
        let payee = value(conn, receipt, "sender")?.unwrap_or_default();
        let sender = value(conn, invoice, "sender")?.unwrap_or_default();
        if !names_match(&payee, &sender) {
            continue;
        }
        fitting.entry(receipt).or_default().push((
            (paid - billed).abs(),
            apart,
            invoice,
            issued.to_string(),
        ));
    }
    let mut asked = Vec::new();
    let mut taken: Vec<i64> = Vec::new();
    for (receipt, mut invoices) in fitting {
        invoices.sort();
        let Some((_, _, invoice, day)) = invoices
            .into_iter()
            .find(|(_, _, invoice, _)| !taken.contains(invoice))
        else {
            continue;
        };
        let Some(cents) =
            value(conn, invoice, "gross")?.and_then(|gross| gross.parse::<i64>().ok())
        else {
            continue;
        };
        taken.push(invoice);
        asked.push(Asked {
            receipt,
            invoice,
            day,
            cents,
        });
    }
    Ok(asked)
}

/// The owner's answer to whether a receipt belongs to the invoice asked about (#163). "Ja" pairs
/// them, and the rules give both one booking. "Nein" is kept as an undone pair, so the receipt
/// stays the payment itself and is not asked again. Returns whether the question was there.
pub fn answer_pair(
    conn: &Connection,
    receipt: i64,
    belongs: bool,
    now: Timestamp,
) -> rusqlite::Result<bool> {
    let Some(asked) = pair_questions(conn)?
        .into_iter()
        .find(|asked| asked.receipt == receipt)
    else {
        return Ok(false);
    };
    conn.execute(
        "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at, undone_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            receipt,
            asked.invoice,
            RULE_OWNER,
            now.to_string(),
            (!belongs).then(|| now.to_string())
        ],
    )?;
    if belongs {
        crate::links::find(conn, now)?;
    }
    Ok(true)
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
