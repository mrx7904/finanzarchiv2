//! One run of the rules: what it knows and what it has done so far.

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, params};
use serde_json::json;

use super::bookings::{Booking, Settlement, free_bookings, settlements};
use super::in_parts::Receipt;
use super::open::Document;
use super::{Link, RULE_PART_RECEIPT, forget_question, parameters};
use crate::kinds::Kind;
use crate::readers::means;

/// The bookings a document asked the owner about, or would have.
pub(super) struct Pointing {
    pub document: i64,
    pub bookings: Vec<i64>,
}

/// A question with one candidate that a rule may decide by itself, once no other document points at it.
pub(super) struct Decided {
    /// The place of the document among the open ones.
    pub document: usize,
    pub booking: i64,
    pub rule: &'static str,
}

pub(super) struct Run<'a> {
    pub conn: &'a Connection,
    pub now: Timestamp,
    /// The open documents in their fixed order.
    pub documents: &'a [Document],
    /// The bookings no document took yet, in their fixed order.
    pub bookings: Vec<Booking>,
    /// As they stood before the run linked anything.
    pub settlements: Vec<Settlement>,
    /// The documents this run linked.
    pub linked: Vec<i64>,
    pub made: usize,
    pub questions: usize,
    /// The other document of each pair of an invoice and its receipt, both ways.
    pub partner: BTreeMap<i64, i64>,
    /// The invoices that look for no booking of their own amount.
    pub paid_by_receipts: Vec<i64>,
    /// The receipts that may be the parts of an invoice, read when the first invoice asks for them.
    pub lone_receipts: Option<Vec<Receipt>>,
    pub pointing: Vec<Pointing>,
    /// The documents this run asked about.
    pub asked: Vec<i64>,
    pub decided: Vec<Decided>,
}

impl<'a> Run<'a> {
    pub(super) fn start(
        conn: &'a Connection,
        now: Timestamp,
        documents: &'a [Document],
    ) -> rusqlite::Result<Self> {
        Ok(Self {
            conn,
            now,
            documents,
            bookings: free_bookings(conn)?,
            settlements: settlements(conn)?,
            linked: Vec::new(),
            made: 0,
            questions: 0,
            partner: BTreeMap::new(),
            paid_by_receipts: Vec::new(),
            lone_receipts: None,
            pointing: Vec::new(),
            asked: Vec::new(),
            decided: Vec::new(),
        })
    }

    pub(super) fn read_the_pairs(&mut self) -> rusqlite::Result<()> {
        self.partner = partners(self.conn)?;
        self.read_the_invoices_paid_by_receipts()
    }

    /// The receipt of a pair was paid from PayPal's balance, or the invoice was paid in parts and takes the
    /// bookings of its receipts.
    pub(super) fn read_the_invoices_paid_by_receipts(&mut self) -> rusqlite::Result<()> {
        self.paid_by_receipts = self
            .conn
            .prepare(
                "SELECT DISTINCT p.invoice_id FROM receipts_of p WHERE p.undone_at IS NULL AND (p.rule = ?1
             OR EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = p.receipt_id AND v.field = ?2 AND v.value = ?3))",
            )?
            .query_map(
                params![RULE_PART_RECEIPT, means::PAID_FROM, means::BALANCE],
                |row| row.get(0),
            )?
            .collect::<rusqlite::Result<_>>()?;
        Ok(())
    }

    /// The day an invoice counts as old from.
    pub(super) fn today(&self) -> Date {
        self.now.to_zoned_datetime(jiff::tz::TimeZone::UTC).date()
    }

    pub(super) fn is_linked(&self, document: &Document) -> bool {
        self.linked.contains(&document.id)
    }

    pub(super) fn has_a_partner(&self, document: &Document) -> bool {
        self.partner.contains_key(&document.id)
    }

    pub(super) fn is_paid_by_its_receipts(&self, document: &Document) -> bool {
        document.kind == Kind::Invoice && self.paid_by_receipts.contains(&document.id)
    }

    pub(super) fn booking(&self, id: i64) -> Option<&Booking> {
        self.bookings.iter().find(|booking| booking.id == id)
    }

    pub(super) fn store(&mut self, link: &Link) -> rusqlite::Result<()> {
        link.store(self.conn, self.now)?;
        self.made += 1;
        Ok(())
    }

    /// A document that has its links is linked for the rest of the run, and its open question is answered.
    pub(super) fn settle(&mut self, document: i64) -> rusqlite::Result<()> {
        self.linked.push(document);
        forget_question(self.conn, document)
    }

    /// A booking a document took is free no more.
    pub(super) fn take(&mut self, booking: i64) {
        self.bookings.retain(|free| free.id != booking);
    }

    /// The owner is asked which of the bookings paid the document, the first ones in their order.
    pub(super) fn ask(
        &mut self,
        document: &Document,
        candidates: Vec<i64>,
    ) -> rusqlite::Result<()> {
        self.conn.execute(
            "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (document_id) DO UPDATE SET candidates = excluded.candidates, answered_at = NULL",
            params![document.id, json!(candidates).to_string(), self.now.to_string()],
        )?;
        self.pointing.push(Pointing {
            document: document.id,
            bookings: candidates,
        });
        self.asked.push(document.id);
        self.questions += 1;
        Ok(())
    }
}

/// The ids of the first bookings a question offers.
pub(super) fn first_candidates(ids: impl Iterator<Item = i64>) -> Vec<i64> {
    ids.take(parameters::MAX_CANDIDATES).collect()
}

/// The other document of each pair of an invoice and its receipt, both ways. The receipts that are parts of an
/// invoice are no such pair: each has a booking of its own.
fn partners(conn: &Connection) -> rusqlite::Result<BTreeMap<i64, i64>> {
    let rows: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT receipt_id, invoice_id FROM receipts_of WHERE undone_at IS NULL AND rule <> ?1",
        )?
        .query_map([RULE_PART_RECEIPT], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = BTreeMap::new();
    for (receipt, invoice) in rows {
        found.insert(receipt, invoice);
        found.insert(invoice, receipt);
    }
    Ok(found)
}
