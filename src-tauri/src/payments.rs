//! Payments over PayPal. A PayPal mail stands for the payment until the seller's invoice comes: same amount,
//! within 10 days, the seller's name or the order number. Then it is that invoice's receipt (`receipts_of`), and
//! the booking it was linked to belongs to the invoice as well. Two mails of one payment, the same transaction
//! code, are one.

use std::collections::BTreeMap;
use std::path::Path;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::links::Link;
use crate::readers::paypal::VIA;

mod questions;

pub use questions::{Asked, answer_pair, pair_questions};

pub const RULE_PAIR: &str = "receipt.seller-invoice:1";
pub const RULE_LINK: &str = "link.receipt:1";
/// A receipt and an invoice with the same invoice number and gross.
pub const RULE_SAME_NUMBER: &str = "receipt.same-number:1";
/// A receipt and an invoice with the same order number whose gross differs a little.
pub const RULE_SAME_ORDER: &str = "receipt.same-order:1";
/// The owner said in "Prüfen" that a receipt belongs to an invoice of another gross.
pub const RULE_OWNER: &str = "receipt.owner:1";
/// The days between the payment and the seller's invoice, either way.
pub const DAYS: i64 = 10;
/// The days between a payment from PayPal's balance and the seller's invoice when only the first word of the
/// names or a number in the text joins them, and between a receipt and an invoice asked about for a number.
pub const CLOSE_DAYS: i32 = 3;
/// A shorter folded name is not looked for inside another: "hm" (H&M) is no part of "schmidt".
const MIN_CONTAINED_NAME: usize = 4;
/// A shorter number is not looked for in the text of a document: a run of digits of that length stands in any
/// phone number.
const MIN_NUMBER_IN_TEXT: usize = 6;
/// The same order number pairs a receipt and an invoice whose gross differs by at most this many percent, or by
/// this many cents: a rounding, a fee of a cent.
const ORDER_PERCENT: i64 = 1;
const ORDER_CENTS: i64 = 100;

/// Pairs every PayPal mail without its seller's invoice to the one invoice that fits, and lets a pair share its
/// booking. Returns how many pairs it made.
pub fn pair(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let mut made = 0;
    for document in paypal_documents(conn)? {
        if is_paired(conn, document)? {
            continue;
        }
        let Some(receipt) = Receipt::read(conn, document)? else {
            continue;
        };
        let mut fitting = Vec::new();
        for invoice in receipt.invoices_of_its_gross(conn)? {
            if receipt.is_of(conn, invoice)? {
                fitting.push(invoice);
            }
        }
        let [invoice] = fitting[..] else {
            continue;
        };
        Pair {
            receipt: document,
            invoice,
            rule: RULE_PAIR,
        }
        .store(conn, now)?;
        made += 1;
    }
    share_bookings(conn, now)?;
    Ok(made)
}

fn paypal_documents(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT DISTINCT document_id FROM field_values WHERE field = ?1 AND value = 'PayPal' ORDER BY document_id",
    )?
    .query_map([VIA], |row| row.get(0))?
    .collect()
}

/// Whether a receipt has a pair, also one the owner took back.
fn is_paired(conn: &Connection, receipt: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM receipts_of WHERE receipt_id = ?1",
            [receipt],
            |_| Ok(()),
        )
        .optional()?
        .is_some())
}

/// A PayPal mail as it looks for its seller's invoice.
struct Receipt {
    document: i64,
    /// As stored, in cents.
    gross: String,
    paid: Date,
    payee: String,
    order: Option<String>,
    /// Paid from PayPal's balance: the mail may name the payment company of the seller.
    from_balance: bool,
}

impl Receipt {
    fn read(conn: &Connection, document: i64) -> rusqlite::Result<Option<Self>> {
        let (Some(gross), Some(paid)) = (
            value_of(conn, document, "gross")?,
            day_of(conn, document, "invoice_date")?,
        ) else {
            return Ok(None);
        };
        Ok(Some(Self {
            document,
            gross,
            paid,
            payee: value_of(conn, document, "sender")?.unwrap_or_default(),
            order: value_of(conn, document, "order_number")?,
            from_balance: value_of(conn, document, crate::readers::means::PAID_FROM)?.as_deref()
                == Some(crate::readers::means::BALANCE),
        }))
    }

    /// The invoices some reader read its gross on. One paired with another payment already is not offered again:
    /// two payments of one amount to one seller made one invoice the receipt of both.
    fn invoices_of_its_gross(&self, conn: &Connection) -> rusqlite::Result<Vec<i64>> {
        conn.prepare(
                "SELECT DISTINCT v.document_id FROM field_values v JOIN documents d ON d.id = v.document_id
                 WHERE v.field = 'gross' AND v.value = ?1 AND d.kind = 'invoice' AND d.id <> ?2
                 AND NOT EXISTS (SELECT 1 FROM field_values p WHERE p.document_id = d.id AND p.field = ?3)
                 AND NOT EXISTS (SELECT 1 FROM receipts_of r WHERE r.invoice_id = d.id AND r.undone_at IS NULL)",
            )?
            .query_map(params![self.gross, self.document, VIA], |row| row.get(0))?
            .collect()
    }

    /// Whether an invoice is the seller's of this payment: the gross as it counts now, within the days, and the
    /// order number, the seller's name or, for a payment from the balance, its payment company.
    fn is_of(&self, conn: &Connection, invoice: i64) -> rusqlite::Result<bool> {
        if value_of(conn, invoice, "gross")?.as_deref() != Some(self.gross.as_str()) {
            return Ok(false);
        }
        let Some(issued) = day_of(conn, invoice, "invoice_date")? else {
            return Ok(false);
        };
        let days_apart = (issued - self.paid).get_days().abs();
        if days_apart > DAYS as i32 {
            return Ok(false);
        }
        let sender = value_of(conn, invoice, "sender")?.unwrap_or_default();
        Ok(self.names_a_number_of(conn, invoice)?
            || names_match(&self.payee, &sender)
            || (self.from_balance
                && days_apart <= CLOSE_DAYS
                && same_seller(
                    conn,
                    &Named {
                        document: self.document,
                        name: &self.payee,
                    },
                    &Named {
                        document: invoice,
                        name: &sender,
                    },
                )?))
    }

    fn names_a_number_of(&self, conn: &Connection, invoice: i64) -> rusqlite::Result<bool> {
        let Some(order) = &self.order else {
            return Ok(false);
        };
        let numbers = [
            value_of(conn, invoice, "order_number")?,
            value_of(conn, invoice, "invoice_number")?,
        ];
        Ok(numbers.iter().flatten().any(|number| number == order))
    }
}

/// A receipt and the invoice it belongs to, as a rule pairs them.
struct Pair {
    receipt: i64,
    invoice: i64,
    rule: &'static str,
}

impl Pair {
    fn store(&self, conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
        conn.execute(
            "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, ?3, ?4)",
            params![self.receipt, self.invoice, self.rule, now.to_string()],
        )?;
        Ok(())
    }
}

/// A receipt that names the number of an invoice of its gross is that invoice's receipt: a shop sends both with
/// one invoice number. Returns how many were paired.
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
        // Any reading made the row. The number and the gross as they count decide, each document once.
        let number = value_of(conn, receipt, "invoice_number")?;
        if taken.contains(&receipt)
            || taken.contains(&invoice)
            || number.is_none()
            || number != value_of(conn, invoice, "invoice_number")?
            || value_of(conn, receipt, "gross")?.is_none()
            || value_of(conn, receipt, "gross")? != value_of(conn, invoice, "gross")?
        {
            continue;
        }
        Pair {
            receipt,
            invoice,
            rule: RULE_SAME_NUMBER,
        }
        .store(conn, now)?;
        taken.extend([receipt, invoice]);
        made += 1;
    }
    Ok(made)
}

/// A receipt and an invoice that name the same order number are one payment also when their gross differs a
/// little, within the days of a pair. The receipt's amount is what was paid, so the invoice waits for the
/// receipt's booking (`links::find`). Exactly one invoice must fit. Returns how many were paired.
pub fn pair_by_order(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let mut fitting: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
    for (receipt, invoice) in documents_of_one_order(conn)? {
        if is_one_order(conn, receipt, invoice)? {
            fitting.entry(receipt).or_default().push(invoice);
        }
    }
    let mut made = 0;
    let mut taken: Vec<i64> = Vec::new();
    for (receipt, invoices) in fitting {
        // Two invoices of one order, its shipments, are no sure pair.
        let [invoice] = invoices[..] else {
            continue;
        };
        if taken.contains(&invoice) {
            continue;
        }
        Pair {
            receipt,
            invoice,
            rule: RULE_SAME_ORDER,
        }
        .store(conn, now)?;
        taken.push(invoice);
        made += 1;
    }
    Ok(made)
}

/// The receipts without a pair and the invoices without a receipt on which some reader read the same order
/// number, as `(receipt, invoice)`.
fn documents_of_one_order(conn: &Connection) -> rusqlite::Result<Vec<(i64, i64)>> {
    conn.prepare(
            "SELECT r.id, i.id FROM documents r JOIN documents i ON i.kind = 'invoice' AND i.id <> r.id
             JOIN field_values ro ON ro.document_id = r.id AND ro.field = 'order_number'
             JOIN field_values io ON io.document_id = i.id AND io.field = 'order_number' AND io.value = ro.value
             WHERE r.kind = 'receipt'
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.receipt_id = r.id)
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.invoice_id = i.id AND p.undone_at IS NULL)
             GROUP BY r.id, i.id ORDER BY r.id, i.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// Whether the values that count make a receipt and an invoice one order: the order number, a gross a little
/// apart at most, and the days of a pair.
fn is_one_order(conn: &Connection, receipt: i64, invoice: i64) -> rusqlite::Result<bool> {
    let order = value_of(conn, receipt, "order_number")?;
    if order
        .as_deref()
        .is_none_or(|order| folded(order).len() < crate::links::parameters::MIN_NUMBER)
        || order != value_of(conn, invoice, "order_number")?
    {
        return Ok(false);
    }
    let (Some(paid), Some(billed)) = (
        cents_of(conn, receipt, "gross")?,
        cents_of(conn, invoice, "gross")?,
    ) else {
        return Ok(false);
    };
    let allowed = (billed.abs().saturating_mul(ORDER_PERCENT) / 100).max(ORDER_CENTS);
    if paid.signum() != billed.signum() || (paid - billed).abs() > allowed {
        return Ok(false);
    }
    Ok(days_apart(conn, receipt, invoice)?.is_some_and(|apart| apart.days <= DAYS as i32))
}

/// The linked document of a pair hands its booking to the other one.
struct Shared {
    linked: i64,
    other: i64,
    linked_is_the_receipt: bool,
    booking: i64,
    cents: i64,
}

/// The booking a paired PayPal mail is linked to paid its invoice as well, also when the mail was linked only
/// after it was paired: at every pass, an invoice of a pair without a link takes its receipt's booking. And the
/// other way round: a receipt whose invoice is linked takes that booking, so it never takes next month's of the
/// same amount. Returns the links made.
pub(crate) fn share_bookings(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let pairs: Vec<Shared> = conn
        .prepare(
            "SELECT l.document_id, p.other, l.document_id = p.receipt_id, l.booking_id, l.cents
             FROM (SELECT receipt_id, receipt_id AS linked, invoice_id AS other FROM receipts_of WHERE undone_at IS NULL AND rule <> ?1
                   UNION ALL
                   SELECT receipt_id, invoice_id AS linked, receipt_id AS other FROM receipts_of WHERE undone_at IS NULL AND rule <> ?1) p
             JOIN links l ON l.document_id = p.linked AND l.undone_at IS NULL AND l.rule <> ?4
             WHERE NOT EXISTS (SELECT 1 FROM links i WHERE i.document_id = p.other AND i.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = p.other AND q.answered_at IS NOT NULL)
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = p.other AND v.field = ?2 AND v.value = ?3)
             ORDER BY p.receipt_id, l.id",
        )?
        .query_map(
            params![
                crate::links::RULE_PART_RECEIPT,
                crate::readers::means::PAID_FROM,
                crate::readers::means::BALANCE,
                crate::paid_by::RULE_LINK
            ],
            |row| {
                Ok(Shared {
                    linked: row.get(0)?,
                    other: row.get(1)?,
                    linked_is_the_receipt: row.get(2)?,
                    booking: row.get(3)?,
                    cents: row.get(4)?,
                })
            },
        )?
        .collect::<rusqlite::Result<_>>()?;
    let mut taken: Vec<i64> = Vec::new();
    for shared in pairs {
        if taken.contains(&shared.other) {
            continue;
        }
        let (rule, inputs) = if shared.linked_is_the_receipt {
            (RULE_LINK, json!({ "receipt": shared.linked }))
        } else {
            (crate::links::RULE_PAIR, json!({ "pair": shared.linked }))
        };
        Link {
            document: shared.other,
            booking: shared.booking,
            cents: shared.cents,
            rule,
            inputs,
        }
        .store(conn, now)?;
        crate::links::forget_question(conn, shared.other)?;
        taken.push(shared.other);
    }
    Ok(taken.len() + share_parts(conn, now)?)
}

/// An invoice paid in parts takes the booking of each receipt that is one of its parts, with that receipt's part
/// of the money. A part the owner took back is not made again, and an invoice the owner answered or marked is left
/// alone. Returns the links made.
fn share_parts(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let parts: Vec<(i64, i64, i64, i64)> = conn
        .prepare(
            "SELECT p.invoice_id, p.receipt_id, l.booking_id, l.cents FROM receipts_of p
             JOIN links l ON l.document_id = p.receipt_id AND l.undone_at IS NULL AND l.rule <> ?2
             WHERE p.undone_at IS NULL AND p.rule = ?1
             AND NOT EXISTS (SELECT 1 FROM links i WHERE i.document_id = p.invoice_id AND i.booking_id = l.booking_id)
             AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = p.invoice_id AND q.answered_at IS NOT NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_by o WHERE o.document_id = p.invoice_id AND o.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_outside o WHERE o.document_id = p.invoice_id AND o.undone_at IS NULL)
             ORDER BY p.invoice_id, l.id",
        )?
        .query_map(
            params![crate::links::RULE_PART_RECEIPT, crate::paid_by::RULE_LINK],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )?
        .collect::<rusqlite::Result<_>>()?;
    for (invoice, receipt, booking, cents) in &parts {
        Link {
            document: *invoice,
            booking: *booking,
            cents: *cents,
            rule: crate::links::RULE_PARTS,
            inputs: json!({ "receipt": receipt, "part": cents }),
        }
        .store(conn, now)?;
        crate::links::forget_question(conn, *invoice)?;
    }
    Ok(parts.len())
}

/// A seam of the tests: the pair of one document as `pairs` gives it for all.
#[cfg(test)]
pub fn pair_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<(i64, bool)>> {
    conn.query_row(
        "SELECT CASE WHEN receipt_id = ?1 THEN invoice_id ELSE receipt_id END, receipt_id = ?1
         FROM receipts_of WHERE (receipt_id = ?1 OR invoice_id = ?1) AND undone_at IS NULL LIMIT 1",
        [document],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
}

/// The pair of every document: the other document and whether the document is the receipt. One query for the
/// whole list of Dokumente instead of one per row.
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
            // A twin that cannot go stays a document of its own and is not counted.
            if !touched_by_owner(conn, *twin)?
                && crate::documents::delete(conn, root, *twin).is_ok()
            {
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

/// A twin with a value, a name, a link or a tax assignment of the owner is the owner's work and stays.
fn touched_by_owner(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM field_values WHERE document_id = ?1 AND reader = 'owner')
                     OR EXISTS (SELECT 1 FROM documents WHERE id = ?1 AND name_by_owner = 1)
                     OR EXISTS (SELECT 1 FROM links WHERE document_id = ?1 AND rule = ?2 AND undone_at IS NULL)
                     OR EXISTS (SELECT 1 FROM tax_assignments WHERE document_id = ?1)",
        params![document, crate::links::RULE_OWNER],
        |row| row.get(0),
    )
}

/// The waiting PayPal mails are decided again once their reader read them, a held one is left. Returns how many
/// were filed.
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

/// The value of a field that counts: the owner's above the readers', as the checks choose it.
fn value_of(conn: &Connection, document: i64, field: &str) -> rusqlite::Result<Option<String>> {
    Ok(crate::checks::chosen_of(conn, document)?
        .get(field)
        .map(|seen| seen.value.clone()))
}

fn day_of(conn: &Connection, document: i64, field: &str) -> rusqlite::Result<Option<Date>> {
    Ok(value_of(conn, document, field)?.and_then(|day| day.parse().ok()))
}

fn cents_of(conn: &Connection, document: i64, field: &str) -> rusqlite::Result<Option<i64>> {
    Ok(value_of(conn, document, field)?.and_then(|cents| cents.parse().ok()))
}

/// How far the days of a receipt and of an invoice lie apart, with the day of the invoice. None when one of them
/// has no day.
struct Apart {
    days: i32,
    issued: Date,
}

fn days_apart(conn: &Connection, receipt: i64, invoice: i64) -> rusqlite::Result<Option<Apart>> {
    let (Some(paid), Some(issued)) = (
        day_of(conn, receipt, "invoice_date")?,
        day_of(conn, invoice, "invoice_date")?,
    ) else {
        return Ok(None);
    };
    Ok(Some(Apart {
        days: (issued - paid).get_days().abs(),
        issued,
    }))
}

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
    short == long || (short.chars().count() >= MIN_CONTAINED_NAME && long.contains(short.as_str()))
}

/// A document with the name it gives the seller.
struct Named<'a> {
    document: i64,
    name: &'a str,
}

/// Whether a receipt names the payment company of an invoice's seller: both names begin with the same word, or a
/// number of the one stands in the text of the other (the order or the invoice number of the invoice in the
/// receipt, the order number of the receipt in the invoice).
fn same_seller(conn: &Connection, receipt: &Named, invoice: &Named) -> rusqlite::Result<bool> {
    if first_word(receipt.name)
        .is_some_and(|word| first_word(invoice.name).as_deref() == Some(word.as_str()))
    {
        return Ok(true);
    }
    let of_invoice: Vec<String> = [
        number_for_a_text(value_of(conn, invoice.document, "order_number")?),
        number_for_a_text(value_of(conn, invoice.document, "invoice_number")?),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !of_invoice.is_empty() {
        let text = folded_text(conn, receipt.document)?;
        if of_invoice
            .iter()
            .any(|number| text.contains(number.as_str()))
        {
            return Ok(true);
        }
    }
    Ok(
        match number_for_a_text(value_of(conn, receipt.document, "order_number")?) {
            Some(order) => folded_text(conn, invoice.document)?.contains(order.as_str()),
            None => false,
        },
    )
}

/// A number folded, when it is long enough to be looked for in a text.
fn number_for_a_text(number: Option<String>) -> Option<String> {
    number
        .map(|number| folded(&number))
        .filter(|number| number.len() >= MIN_NUMBER_IN_TEXT)
}

/// The first word of a name, when it can tell a seller: no legal form, long enough, no word every payment company
/// carries.
fn first_word(name: &str) -> Option<String> {
    let lowered = crate::naming::without_legal_form(name).to_lowercase();
    lowered
        .split(|c: char| !c.is_alphanumeric())
        .find(|word| !word.is_empty())
        .filter(|word| {
            word.chars().count() >= crate::links::parameters::MIN_WORD
                && !crate::links::parameters::COMMON_WORDS.contains(word)
        })
        .map(str::to_owned)
}

/// A number as it is compared with a text: its letters and digits, lowered.
fn folded(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn folded_text(conn: &Connection, document: i64) -> rusqlite::Result<String> {
    Ok(folded(
        &crate::documents::lines_of(conn, document)?.join(" "),
    ))
}

#[cfg(test)]
mod tests;
