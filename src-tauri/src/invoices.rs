//! Invoices open and paid: for every filed invoice the core says whether a booking paid it, whether it is still
//! open, or overdue, and when no booking is to be expected any more. The rules stand in
//! `knowledge/decision-payments.md`, "Open and paid".

use std::collections::{BTreeMap, HashMap, HashSet};

use jiff::civil::Date;
use rusqlite::Connection;

use crate::checks::Seen;

/// An invoice that names no due date is due this many days after its date.
pub const DUE_AFTER_DAYS: i64 = 30;

/// The payment of a filed invoice as the window knows it: who paid and from where stand beside it in the row. The
/// core reckons it each time, so no spelling of it is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PaymentState {
    Paid,
    /// A credit note whose money came in.
    Credited,
    Open,
    Overdue,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payment {
    /// A booking paid it, or a PayPal receipt paired with it, on that day.
    Paid {
        day: Option<Date>,
    },
    /// Another person paid it for the owner: who, the day of the owner's last transfer to that person for it
    /// (else the day the owner said so), and the owner's share in cents.
    PaidBy {
        party: i64,
        name: String,
        day: Option<Date>,
        share: i64,
    },
    /// Paid from an account the archive has no statements of, as the owner said: the day of the invoice.
    Outside {
        day: Option<Date>,
    },
    /// A credit note whose money came into an account on that day.
    Credited {
        day: Option<Date>,
    },
    Open {
        due: Date,
    },
    Overdue {
        due: Date,
    },
    /// Older than the first statement of every account: no booking of the archive could have paid it.
    NotExpected,
}

impl Payment {
    /// German, for the owner.
    pub fn word(&self) -> Option<&'static str> {
        match self {
            Self::Paid { .. } | Self::PaidBy { .. } | Self::Outside { .. } => Some("bezahlt"),
            Self::Credited { .. } => Some("erstattet"),
            Self::Open { .. } => Some("offen"),
            Self::Overdue { .. } => Some("überfällig"),
            Self::NotExpected => None,
        }
    }

    /// What the window shows of it, None where no booking is to be expected.
    pub fn state(&self) -> Option<PaymentState> {
        match self {
            Self::Paid { .. } | Self::PaidBy { .. } | Self::Outside { .. } => {
                Some(PaymentState::Paid)
            }
            Self::Credited { .. } => Some(PaymentState::Credited),
            Self::Open { .. } => Some(PaymentState::Open),
            Self::Overdue { .. } => Some(PaymentState::Overdue),
            Self::NotExpected => None,
        }
    }

    /// The day the word goes with: the day paid, or the day due.
    pub fn day(&self) -> Option<Date> {
        match self {
            Self::Paid { day }
            | Self::PaidBy { day, .. }
            | Self::Outside { day }
            | Self::Credited { day } => *day,
            Self::Open { due } | Self::Overdue { due } => Some(*due),
            Self::NotExpected => None,
        }
    }

    /// Not paid yet as far as the archive knows: open, or overdue.
    pub fn is_unpaid(&self) -> bool {
        matches!(self, Self::Open { .. } | Self::Overdue { .. })
    }

    pub fn payer(&self) -> Option<Payer<'_>> {
        match self {
            Self::PaidBy { name, share, .. } => Some(Payer {
                name: name.as_str(),
                share: *share,
            }),
            _ => None,
        }
    }

    pub fn outside(&self) -> bool {
        matches!(self, Self::Outside { .. })
    }
}

/// The person who paid an invoice for the owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Payer<'a> {
    pub name: &'a str,
    /// The owner's share, in cents.
    pub share: i64,
}

const ISO_DAY_LETTERS: usize = 10;

/// The day of a stored day or moment, which begins with it.
pub(crate) fn date_of(text: &str) -> Option<Date> {
    text.get(..ISO_DAY_LETTERS)?.parse().ok()
}

/// The payment of every filed invoice, by document, as of `today`. An invoice without an amount has none: a mail
/// that only tells of one has nothing to pay.
pub fn payments(conn: &Connection, today: Date) -> rusqlite::Result<HashMap<i64, Payment>> {
    let invoices: Vec<(i64, String)> = conn
        .prepare(
            "SELECT id, imported_at FROM documents WHERE kind = 'invoice' AND state = 'filed'",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let known = Known::read(conn)?;
    let mut found = HashMap::new();
    for (document, imported_at) in invoices {
        let invoice = Invoice {
            document,
            imported_at: &imported_at,
        };
        if let Some(payment) = known.payment_of(conn, &invoice, today)? {
            found.insert(document, payment);
        }
    }
    Ok(found)
}

struct Invoice<'a> {
    document: i64,
    imported_at: &'a str,
}

/// What the archive knows of the payments of all invoices, read once.
struct Known {
    /// The day of the last booking linked to a document.
    linked: HashMap<i64, Option<Date>>,
    receipt_of: HashMap<i64, i64>,
    /// Before the first statement of any account no booking is known at all.
    first_statement: Option<Date>,
    paid_by_other: HashMap<i64, crate::paid_by::Paid>,
    outside: HashMap<i64, crate::paid_outside::Marked>,
    credit_notes: HashSet<i64>,
}

impl Known {
    fn read(conn: &Connection) -> rusqlite::Result<Self> {
        let linked = linked_days(conn)?;
        let receipts: Vec<(i64, i64)> = conn
            .prepare("SELECT invoice_id, receipt_id FROM receipts_of WHERE undone_at IS NULL")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let first_statement: Option<String> = conn.query_row(
            "SELECT min(first) FROM (SELECT min(opening_day) AS first FROM statements GROUP BY account_id)",
            [],
            |row| row.get(0),
        )?;
        let paid_by_other = crate::paid_by::payers(conn)?;
        let outside = crate::paid_outside::marked(conn)?;
        let credit_notes = conn
            .prepare("SELECT DISTINCT v.document_id FROM field_values v WHERE v.field = ?1")?
            .query_map([crate::readers::means::CREDIT_NOTE], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self {
            linked,
            receipt_of: receipts.into_iter().collect(),
            first_statement: first_statement.as_deref().and_then(date_of),
            paid_by_other,
            outside,
            credit_notes,
        })
    }

    fn payment_of(
        &self,
        conn: &Connection,
        invoice: &Invoice,
        today: Date,
    ) -> rusqlite::Result<Option<Payment>> {
        if let Some(decided) = self.decided_by_owner(invoice.document) {
            return Ok(Some(decided));
        }
        let linked = self.linked.get(&invoice.document);
        // A credit note is no invoice to pay, so it is never open or overdue: it says something only once its
        // money came in.
        if self.credit_notes.contains(&invoice.document) {
            return Ok(Some(match linked {
                Some(day) => Payment::Credited { day: *day },
                None => Payment::NotExpected,
            }));
        }
        if let Some(day) = linked {
            return Ok(Some(Payment::Paid { day: *day }));
        }
        let chosen = crate::checks::chosen_of(conn, invoice.document)?;
        if let Some(receipt) = self.receipt_of.get(&invoice.document) {
            let day = day_of(&crate::checks::chosen_of(conn, *receipt)?, "invoice_date");
            return Ok(Some(Payment::Paid { day }));
        }
        if !chosen.contains_key("gross") {
            return Ok(None);
        }
        let Some(dated) = day_of(&chosen, "invoice_date").or_else(|| date_of(invoice.imported_at))
        else {
            return Ok(None);
        };
        if self.first_statement.is_none_or(|first| dated < first) {
            return Ok(Some(Payment::NotExpected));
        }
        let due = day_of(&chosen, "due_date")
            .unwrap_or_else(|| crate::links::plus(dated, DUE_AFTER_DAYS));
        Ok(Some(if due < today {
            Payment::Overdue { due }
        } else {
            Payment::Open { due }
        }))
    }

    /// What the owner said of an invoice stands above its links: the transfers to a person who paid it are links
    /// too, but they are the owner's share, not the payment of the invoice.
    fn decided_by_owner(&self, document: i64) -> Option<Payment> {
        if let Some(paid) = self.paid_by_other.get(&document) {
            return Some(Payment::PaidBy {
                party: paid.party,
                name: paid.name.clone(),
                day: paid.day,
                share: paid.share,
            });
        }
        self.outside
            .get(&document)
            .map(|marked| Payment::Outside { day: marked.day })
    }
}

fn linked_days(conn: &Connection) -> rusqlite::Result<HashMap<i64, Option<Date>>> {
    let links: Vec<(i64, String)> = conn
        .prepare("SELECT l.document_id, b.day FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.undone_at IS NULL ORDER BY b.day")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(links
        .into_iter()
        .map(|(document, day)| (document, date_of(&day)))
        .collect())
}

fn day_of(chosen: &BTreeMap<String, Seen>, field: &str) -> Option<Date> {
    chosen.get(field).and_then(|seen| date_of(&seen.value))
}

/// For "Start".
pub fn overdue(conn: &Connection, today: Date) -> rusqlite::Result<u32> {
    let count = payments(conn, today)?
        .values()
        .filter(|payment| matches!(payment, Payment::Overdue { .. }))
        .count();
    // More invoices than the type holds are counted as its most.
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests;
