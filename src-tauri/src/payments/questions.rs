//! The receipts the owner is asked about in "Prüfen": does this receipt belong to that invoice?

use std::collections::BTreeMap;

use jiff::Timestamp;
use rusqlite::{Connection, params};

use super::sellers::{folded, folded_text, names_match};
use super::{
    CLOSE_DAYS, DAYS, MIN_NUMBER_IN_TEXT, RULE_OWNER, VIA, cents_of, days_apart, value_of,
};

/// A receipt that may belong to an invoice, with the invoice's day and gross for the question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub receipt: i64,
    pub invoice: i64,
    pub day: String,
    pub cents: i64,
}

/// An invoice a receipt may belong to. The order of the fields is the order a receipt chooses by: the nearest in
/// amount, then in days.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Fitting {
    cents_apart: i64,
    days_apart: i32,
    invoice: i64,
    issued: String,
}

/// The receipts asked about in "Prüfen": a filed receipt without a pair whose payee and day fit a filed invoice of
/// another gross, the two no further apart than a booking asked about lies from its document (`links::near`). A
/// fee, a discount or another currency makes them differ, so the owner says whether they are one payment. Each
/// receipt is asked about one invoice and each invoice once. So is a receipt whose order number stands in the text
/// of an invoice of its gross within a few days. Nothing is stored: the question is there as long as its documents
/// say so.
pub fn pair_questions(conn: &Connection) -> rusqlite::Result<Vec<Asked>> {
    let mut fitting: BTreeMap<i64, Vec<Fitting>> = BTreeMap::new();
    for (receipt, invoice) in near_in_gross(conn)? {
        if let Some(found) = fits_but_for_the_gross(conn, receipt, invoice)? {
            fitting.entry(receipt).or_default().push(found);
        }
    }
    for (receipt, invoice) in of_one_gross_and_order(conn)? {
        if let Some(found) = names_the_order_in_its_text(conn, receipt, invoice)? {
            fitting.entry(receipt).or_default().push(found);
        }
    }
    let mut asked = Vec::new();
    let mut taken: Vec<i64> = Vec::new();
    for (receipt, mut invoices) in fitting {
        invoices.sort();
        let Some(nearest) = invoices
            .into_iter()
            .find(|found| !taken.contains(&found.invoice))
        else {
            continue;
        };
        let Some(cents) = cents_of(conn, nearest.invoice, "gross")? else {
            continue;
        };
        taken.push(nearest.invoice);
        asked.push(Asked {
            receipt,
            invoice: nearest.invoice,
            day: nearest.issued,
            cents,
        });
    }
    Ok(asked)
}

/// The filed receipts without a pair and the filed invoices without a receipt on which some reader read another
/// gross and a day within the days of a pair, as `(receipt, invoice)`. A receipt that only authorises an amount
/// asks nothing: what was authorised is not what was paid, so another gross is no doubt about it.
fn near_in_gross(conn: &Connection) -> rusqlite::Result<Vec<(i64, i64)>> {
    conn.prepare(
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
             AND NOT EXISTS (SELECT 1 FROM field_values a WHERE a.document_id = r.id AND a.field = ?3)
             ORDER BY r.id, i.id",
        )?
        .query_map(
            params![DAYS, VIA, crate::readers::paypal::AUTHORISED],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?
        .collect()
}

/// Whether the values that count make a receipt and an invoice one payment but for the gross: the two near each
/// other, the days of a pair, the same seller.
fn fits_but_for_the_gross(
    conn: &Connection,
    receipt: i64,
    invoice: i64,
) -> rusqlite::Result<Option<Fitting>> {
    let (Some(paid), Some(billed)) = (
        cents_of(conn, receipt, "gross")?,
        cents_of(conn, invoice, "gross")?,
    ) else {
        return Ok(None);
    };
    if !crate::links::near(billed, paid) {
        return Ok(None);
    }
    let Some(apart) = days_apart(conn, receipt, invoice)?.filter(|apart| apart.days <= DAYS as i32)
    else {
        return Ok(None);
    };
    let payee = value_of(conn, receipt, "sender")?.unwrap_or_default();
    let sender = value_of(conn, invoice, "sender")?.unwrap_or_default();
    if !names_match(&payee, &sender) {
        return Ok(None);
    }
    Ok(Some(Fitting {
        cents_apart: (paid - billed).abs(),
        days_apart: apart.days,
        invoice,
        issued: apart.issued.to_string(),
    }))
}

/// The filed receipts with an order number and the filed invoices on which some reader read the same gross and a
/// day close by, as `(receipt, invoice)`.
fn of_one_gross_and_order(conn: &Connection) -> rusqlite::Result<Vec<(i64, i64)>> {
    conn.prepare(
            "SELECT DISTINCT r.id, i.id FROM documents r
             JOIN documents i ON i.kind = 'invoice' AND i.state = 'filed' AND i.id <> r.id
             JOIN field_values ro ON ro.document_id = r.id AND ro.field = 'order_number'
             JOIN field_values rg ON rg.document_id = r.id AND rg.field = 'gross'
             JOIN field_values ig ON ig.document_id = i.id AND ig.field = 'gross' AND ig.value = rg.value
             JOIN field_values rd ON rd.document_id = r.id AND rd.field = 'invoice_date'
             JOIN field_values iv ON iv.document_id = i.id AND iv.field = 'invoice_date'
             WHERE r.kind = 'receipt' AND r.state = 'filed'
             AND abs(julianday(rd.value) - julianday(iv.value)) <= ?1
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.receipt_id = r.id)
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.invoice_id = i.id AND p.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM field_values p WHERE p.document_id = i.id AND p.field = ?2)
             ORDER BY r.id, i.id",
        )?
        .query_map(params![CLOSE_DAYS, VIA], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// Whether the order number of a receipt stands in the text of an invoice of its gross close by, however the two
/// name the seller: the reader of the invoice did not take the number, so no rule pairs them.
fn names_the_order_in_its_text(
    conn: &Connection,
    receipt: i64,
    invoice: i64,
) -> rusqlite::Result<Option<Fitting>> {
    let Some(order) = value_of(conn, receipt, "order_number")?
        .map(|order| folded(&order))
        .filter(|order| order.len() >= MIN_NUMBER_IN_TEXT)
    else {
        return Ok(None);
    };
    let paid = value_of(conn, receipt, "gross")?;
    if paid.is_none() || paid != value_of(conn, invoice, "gross")? {
        return Ok(None);
    }
    let Some(apart) = days_apart(conn, receipt, invoice)? else {
        return Ok(None);
    };
    if apart.days > CLOSE_DAYS || !folded_text(conn, invoice)?.contains(order.as_str()) {
        return Ok(None);
    }
    Ok(Some(Fitting {
        cents_apart: 0,
        days_apart: apart.days,
        invoice,
        issued: apart.issued.to_string(),
    }))
}

/// The owner's answer to whether a receipt belongs to the invoice asked about. "Ja" pairs them and runs the rules,
/// which give both one booking. "Nein" is kept as an undone pair, so the receipt stays the payment itself and is
/// not asked again. Returns whether the question was there.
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
