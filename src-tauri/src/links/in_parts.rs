//! An invoice paid in two or three parts: no booking has its amount, the parts together do. And the last pass: a
//! whole made of a part that has its booking and one booking more.

use jiff::civil::Date;
use rusqlite::{Connection, params};
use serde_json::json;

use super::bookings::Booking;
use super::open::Document;
use super::release::forget_candidate;
use super::run::Run;
use super::{Link, RULE_PART_RECEIPT, RULE_PARTS, day, forget_question, parameters};
use crate::kinds::Kind;
use crate::readers::means;

/// What may be a part of an invoice: a receipt or a booking, with the amount as a booking has it.
pub(super) struct Part {
    pub id: i64,
    pub day: Date,
    pub cents: i64,
}

/// The two or three of the candidates that lie within `PARTS_DAYS` of each other and whose amounts make the total,
/// when exactly one such choice exists: a ride and its tip. Two choices are no sure one.
pub(super) fn parts_of(candidates: &[Part], total: i64) -> Option<Vec<i64>> {
    if total == 0 || candidates.len() > parameters::MAX_PART_CANDIDATES {
        return None;
    }
    let fit: Vec<&Part> = candidates
        .iter()
        .filter(|part| part.cents.signum() == total.signum() && part.cents.abs() < total.abs())
        .collect();
    let mut found: Vec<Vec<i64>> = Vec::new();
    for (a, first) in fit.iter().enumerate() {
        for (b, second) in fit.iter().enumerate().skip(a + 1) {
            found.extend(if_they_make(&[first, second], total));
            for third in fit.iter().skip(b + 1) {
                found.extend(if_they_make(&[first, second, third], total));
            }
        }
    }
    match found.as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

fn if_they_make(parts: &[&Part], total: i64) -> Option<Vec<i64>> {
    let sum: i64 = parts.iter().map(|part| part.cents).sum();
    let first = parts.iter().map(|part| part.day).min()?;
    let last = parts.iter().map(|part| part.day).max()?;
    (sum == total && (last - first).get_days() <= parameters::PARTS_DAYS)
        .then(|| parts.iter().map(|part| part.id).collect())
}

/// A filed receipt without a pair, as it may be a part of an invoice.
pub(super) struct Receipt {
    id: i64,
    party: Option<i64>,
    payee: String,
    day: Date,
    cents: i64,
}

fn lone_receipts(conn: &Connection) -> rusqlite::Result<Vec<Receipt>> {
    let rows: Vec<(i64, Option<i64>)> = conn
        .prepare(
            "SELECT d.id, d.party_id FROM documents d WHERE d.state = 'filed' AND d.kind = 'receipt'
             AND NOT EXISTS (SELECT 1 FROM receipts_of p WHERE p.receipt_id = d.id) ORDER BY d.id",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut receipts = Vec::new();
    for (id, party) in rows {
        let chosen = crate::checks::chosen_of(conn, id)?;
        let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let (Some(cents), Some(on)) = (
            get("gross").and_then(|value| value.parse::<i64>().ok()),
            get("invoice_date").and_then(|value| day(&value)),
        ) else {
            continue;
        };
        receipts.push(Receipt {
            id,
            party,
            payee: get("sender").unwrap_or_default(),
            day: on,
            cents,
        });
    }
    Ok(receipts)
}

/// A filed invoice with one booking of its whole amount: it may be the part of a whole, the ride of a ride with a
/// tip.
struct Paid {
    id: i64,
    party: Option<i64>,
    sender: String,
    on: Date,
    cents: i64,
    booking: i64,
    booked: Date,
}

/// The filed invoices each linked to exactly one booking, with its whole amount. A part of a settlement or of a
/// payment for several is none.
fn paid_invoices(conn: &Connection) -> rusqlite::Result<Vec<Paid>> {
    struct Row {
        invoice: i64,
        party: Option<i64>,
        booking: i64,
        taken_of_the_booking: i64,
        booked: String,
    }
    let rows: Vec<Row> = conn
        .prepare(
            "SELECT d.id, d.party_id, l.booking_id, l.cents, b.day FROM documents d
             JOIN links l ON l.document_id = d.id AND l.undone_at IS NULL
             JOIN bookings b ON b.id = l.booking_id AND b.replaced_by IS NULL
             WHERE d.state = 'filed' AND d.kind = 'invoice' AND l.rule <> ?1
             AND (SELECT count(*) FROM links o WHERE o.document_id = d.id AND o.undone_at IS NULL) = 1
             AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = ?2)
             ORDER BY d.id",
        )?
        .query_map(
            params![crate::paid_by::RULE_LINK, means::CREDIT_NOTE],
            |row| {
                Ok(Row {
                    invoice: row.get(0)?,
                    party: row.get(1)?,
                    booking: row.get(2)?,
                    taken_of_the_booking: row.get(3)?,
                    booked: row.get(4)?,
                })
            },
        )?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = Vec::new();
    for row in rows {
        let chosen = crate::checks::chosen_of(conn, row.invoice)?;
        let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let (Some(gross), Some(on), Some(booked)) = (
            get("gross").and_then(|value| value.parse::<i64>().ok()),
            get("invoice_date").and_then(|value| day(&value)),
            day(&row.booked),
        ) else {
            continue;
        };
        if row.taken_of_the_booking != -gross {
            continue;
        }
        found.push(Paid {
            id: row.invoice,
            party: row.party,
            sender: get("sender").unwrap_or_default(),
            on,
            cents: -gross,
            booking: row.booking,
            booked,
        });
    }
    Ok(found)
}

/// The invoice of a ride with its tip, the smaller invoice of the ride that has its booking, and the one free
/// booking of the rest.
struct Whole<'p> {
    part: &'p Paid,
    rest: i64,
    rest_cents: i64,
    rest_day: Date,
}

impl Run<'_> {
    /// Whether the invoice was settled as one paid in parts: by the receipts of its payee around its date, each a
    /// payment of its own with a booking of its own, else by the bookings of its payee in its days.
    pub(super) fn link_in_parts(&mut self, document: &Document) -> rusqlite::Result<bool> {
        if document.kind != Kind::Invoice || document.credit || self.has_a_partner(document) {
            return Ok(false);
        }
        if self.pair_with_part_receipts(document)? {
            return Ok(true);
        }
        let bookings: Vec<Part> = self
            .bookings
            .iter()
            .filter(|booking| {
                document.has_in_its_days(booking)
                    && booking.can_have_paid(document)
                    && (document.is_party_of(booking) || document.has_a_word_in(booking))
            })
            .map(|booking| Part {
                id: booking.id,
                day: booking.day,
                cents: booking.cents,
            })
            .collect();
        let Some(parts) = parts_of(&bookings, document.cents)
            .filter(|parts| !self.holds_the_whole_of_a_sibling(document, parts))
        else {
            return Ok(false);
        };
        for part in bookings.iter().filter(|part| parts.contains(&part.id)) {
            self.store(&Link {
                document: document.id,
                booking: part.id,
                cents: part.cents,
                rule: RULE_PARTS,
                inputs: json!({ "party": document.party, "cents": document.cents, "parts": parts, "part": part.cents, "day": part.day.to_string() }),
            })?;
        }
        self.settle(document.id)?;
        self.bookings.retain(|free| !parts.contains(&free.id));
        Ok(true)
    }

    /// The receipts that are the parts of an invoice become its receipts. Their bookings become its own when the
    /// pairs share their bookings.
    fn pair_with_part_receipts(&mut self, document: &Document) -> rusqlite::Result<bool> {
        if self.lone_receipts.is_none() {
            self.lone_receipts = Some(lone_receipts(self.conn)?);
        }
        let around: Vec<Part> = self
            .lone_receipts
            .iter()
            .flatten()
            .filter(|receipt| {
                (receipt.day - document.on).get_days().abs() <= crate::payments::DAYS as i32
                    && ((document.party.is_some() && receipt.party == document.party)
                        || crate::payments::names_match(&receipt.payee, &document.sender))
            })
            .map(|receipt| Part {
                id: receipt.id,
                day: receipt.day,
                // The gross of a receipt is positive, the invoice's amount is money out.
                cents: -receipt.cents,
            })
            .collect();
        let Some(parts) = parts_of(&around, document.cents) else {
            return Ok(false);
        };
        for receipt in &parts {
            self.conn.execute(
                "INSERT INTO receipts_of (receipt_id, invoice_id, rule, decided_at) VALUES (?1, ?2, ?3, ?4)",
                params![receipt, document.id, RULE_PART_RECEIPT, self.now.to_string()],
            )?;
        }
        if let Some(lone) = self.lone_receipts.as_mut() {
            lone.retain(|receipt| !parts.contains(&receipt.id));
        }
        forget_question(self.conn, document.id)?;
        Ok(true)
    }

    /// A booking that is the whole amount of another open invoice of the payee and day is that one's: the invoice
    /// of a ride beside the invoice of the ride with its tip. The whole is found in the last pass, once its part
    /// is linked.
    fn holds_the_whole_of_a_sibling(&self, document: &Document, parts: &[i64]) -> bool {
        self.documents.iter().any(|other| {
            other.id != document.id
                && other.kind == Kind::Invoice
                && other.on == document.on
                && !self.is_linked(other)
                && document.same_party(other)
                && self
                    .bookings
                    .iter()
                    .any(|booking| parts.contains(&booking.id) && booking.cents == other.cents)
        })
    }

    /// The last pass. A service sends one invoice of the ride and one of the ride with its tip, and books the two
    /// apart. The invoice of the ride has its booking, so the whole finds neither part free. It takes the booking
    /// of the smaller invoice of its payee and day and the one free booking of the payee within `PARTS_DAYS` of it
    /// that makes up its amount. Two choices are no sure one.
    pub(super) fn link_wholes(&mut self) -> rusqlite::Result<()> {
        self.read_the_invoices_paid_by_receipts()?;
        let documents = self.documents;
        let mut paid: Option<Vec<Paid>> = None;
        for document in documents {
            if self.is_linked(document)
                || document.kind != Kind::Invoice
                || document.credit
                || self.has_a_partner(document)
                || self.paid_by_receipts.contains(&document.id)
            {
                continue;
            }
            if paid.is_none() {
                paid = Some(paid_invoices(self.conn)?);
            }
            let known = paid.as_deref().unwrap_or_default();
            let Some(whole) = self.whole_of(document, known) else {
                continue;
            };
            let (part, rest) = (whole.part.id, whole.rest);
            for (booking, cents, on) in [
                (whole.part.booking, whole.part.cents, whole.part.booked),
                (whole.rest, whole.rest_cents, whole.rest_day),
            ] {
                self.store(&Link {
                    document: document.id,
                    booking,
                    cents,
                    rule: RULE_PARTS,
                    inputs: json!({ "party": document.party, "cents": document.cents, "whole_of": part, "part": cents, "day": on.to_string() }),
                })?;
            }
            self.settle(document.id)?;
            self.take(rest);
            forget_candidate(self.conn, rest)?;
            // The smaller invoice says what it is.
            crate::checks::name_part(self.conn, part)?;
        }
        Ok(())
    }

    fn whole_of<'p>(&self, document: &Document, paid: &'p [Paid]) -> Option<Whole<'p>> {
        let mut found: Vec<Whole> = Vec::new();
        for part in paid.iter().filter(|part| {
            part.id != document.id
                && part.on == document.on
                && part.cents.signum() == document.cents.signum()
                && part.cents.abs() < document.cents.abs()
                && ((document.party.is_some() && part.party == document.party)
                    || crate::payments::names_match(&part.sender, &document.sender))
        }) {
            let rest = document.cents - part.cents;
            let is_the_rest = |booking: &&Booking| {
                booking.cents == rest
                    && booking.id != part.booking
                    && (booking.day - part.booked).get_days().abs() <= parameters::PARTS_DAYS
                    && booking.can_have_paid(document)
                    && document.named_by(booking.party, &booking.purpose)
            };
            found.extend(
                self.bookings
                    .iter()
                    .filter(is_the_rest)
                    .map(|booking| Whole {
                        part,
                        rest: booking.id,
                        rest_cents: booking.cents,
                        rest_day: booking.day,
                    }),
            );
        }
        match found.len() {
            1 => found.pop(),
            _ => None,
        }
    }
}
