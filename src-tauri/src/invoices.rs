//! Invoices open and paid (#63): for every filed invoice the core says whether a booking paid it, whether it is still
//! open, or overdue, and when no booking is to be expected any more. The rules stand in
//! `knowledge/decision-payments.md`, "Open and paid".

use std::collections::HashMap;

use jiff::civil::Date;
use rusqlite::Connection;

/// The days after the date of an invoice that it is due when it names no due date.
pub const DUE_AFTER_DAYS: i64 = 30;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Payment {
    /// A booking paid it, or a PayPal receipt paired with it, on that day.
    Paid { day: Option<Date> },
    /// Another person paid it for the owner (#166): who, the day of the owner's last transfer to that person for it
    /// (else the day the owner said so), and the owner's share in cents.
    PaidBy {
        party: i64,
        name: String,
        day: Option<Date>,
        share: i64,
    },
    /// Paid from an account the archive has no statements of (#167), as the owner said: the day of the invoice.
    Outside { day: Option<Date> },
    /// A credit note whose money came into an account on that day (#167).
    Credited { day: Option<Date> },
    /// Not paid yet, due on that day.
    Open { due: Date },
    /// Not paid, and the day it was due has passed.
    Overdue { due: Date },
    /// Older than the first statement of every account: no booking of the archive could have paid it.
    NotExpected,
}

impl Payment {
    /// The word of the state in the window.
    pub fn word(&self) -> Option<&'static str> {
        match self {
            Self::Paid { .. } | Self::PaidBy { .. } | Self::Outside { .. } => Some("bezahlt"),
            Self::Credited { .. } => Some("erstattet"),
            Self::Open { .. } => Some("offen"),
            Self::Overdue { .. } => Some("überfällig"),
            Self::NotExpected => None,
        }
    }

    /// The state as the window receives it.
    pub fn code(&self) -> Option<&'static str> {
        match self {
            Self::Paid { .. } | Self::PaidBy { .. } | Self::Outside { .. } => Some("paid"),
            Self::Credited { .. } => Some("credited"),
            Self::Open { .. } => Some("open"),
            Self::Overdue { .. } => Some("overdue"),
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

    /// The person who paid it for the owner, and the owner's share in cents (#166).
    pub fn payer(&self) -> Option<(&str, i64)> {
        match self {
            Self::PaidBy { name, share, .. } => Some((name.as_str(), *share)),
            _ => None,
        }
    }

    /// Whether the owner said it was paid from an account without statements (#167).
    pub fn outside(&self) -> bool {
        matches!(self, Self::Outside { .. })
    }
}

fn date_of(text: &str) -> Option<Date> {
    text.get(..10)?.parse().ok()
}

/// The payment of every filed invoice, by document, as of `today`.
pub fn payments(conn: &Connection, today: Date) -> rusqlite::Result<HashMap<i64, Payment>> {
    let invoices: Vec<(i64, String)> = conn
        .prepare(
            "SELECT id, imported_at FROM documents WHERE kind = 'invoice' AND state = 'filed'",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut paid_by_link: HashMap<i64, Option<Date>> = HashMap::new();
    let links: Vec<(i64, String)> = conn
        .prepare("SELECT l.document_id, b.day FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.undone_at IS NULL ORDER BY b.day")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (document, day) in links {
        paid_by_link.insert(document, date_of(&day));
    }
    let receipts: Vec<(i64, i64)> = conn
        .prepare("SELECT invoice_id, receipt_id FROM receipts_of WHERE undone_at IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let receipt_of: HashMap<i64, i64> = receipts.into_iter().collect();
    // The first statement of each account; before the earliest of them no booking is known at all.
    let first_statement: Option<String> = conn.query_row(
        "SELECT min(first) FROM (SELECT min(opening_day) AS first FROM statements GROUP BY account_id)",
        [],
        |row| row.get(0),
    )?;
    let first_statement = first_statement.as_deref().and_then(date_of);
    let mut paid_by_other = crate::paid_by::payers(conn)?;
    let outside = crate::paid_outside::marked(conn)?;
    // The credit notes (#167): no invoice to pay, so never open or overdue.
    let credit_notes: std::collections::HashSet<i64> = conn
        .prepare("SELECT DISTINCT v.document_id FROM field_values v WHERE v.field = ?1")?
        .query_map([crate::readers::means::CREDIT_NOTE], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = HashMap::new();
    for (document, imported_at) in invoices {
        // The owner's decision comes first (#166): its transfers are links too, but they are the owner's share, not
        // the payment of the invoice.
        if let Some(paid) = paid_by_other.remove(&document) {
            found.insert(
                document,
                Payment::PaidBy {
                    party: paid.party,
                    name: paid.name,
                    day: paid.day,
                    share: paid.share,
                },
            );
            continue;
        }
        // So does the owner's word that an account without statements paid it (#167).
        if let Some(marked) = outside.get(&document) {
            found.insert(document, Payment::Outside { day: marked.day });
            continue;
        }
        // A credit note says something only once its money came in (#167).
        if credit_notes.contains(&document) {
            found.insert(
                document,
                match paid_by_link.get(&document) {
                    Some(day) => Payment::Credited { day: *day },
                    None => Payment::NotExpected,
                },
            );
            continue;
        }
        if let Some(day) = paid_by_link.get(&document) {
            found.insert(document, Payment::Paid { day: *day });
            continue;
        }
        let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
        let day_of = |field: &str| chosen.get(field).and_then(|seen| date_of(&seen.value));
        if let Some(receipt) = receipt_of.get(&document) {
            let receipt_values = crate::checks::chosen(&crate::checks::values(conn, *receipt)?);
            let day = receipt_values
                .get("invoice_date")
                .and_then(|seen| date_of(&seen.value));
            found.insert(document, Payment::Paid { day });
            continue;
        }
        // An invoice without an amount has nothing to pay (#170): a mail that only tells of one says nothing.
        if !chosen.contains_key("gross") {
            continue;
        }
        let dated = day_of("invoice_date").or_else(|| date_of(&imported_at));
        let Some(dated) = dated else {
            continue;
        };
        if first_statement.is_none_or(|first| dated < first) {
            found.insert(document, Payment::NotExpected);
            continue;
        }
        let due = day_of("due_date").unwrap_or_else(|| {
            dated
                .checked_add(jiff::Span::new().days(DUE_AFTER_DAYS))
                .unwrap_or(dated)
        });
        found.insert(
            document,
            if due < today {
                Payment::Overdue { due }
            } else {
                Payment::Open { due }
            },
        );
    }
    Ok(found)
}

/// How many invoices are overdue, for "Start".
pub fn overdue(conn: &Connection, today: Date) -> rusqlite::Result<u32> {
    let count = payments(conn, today)?
        .values()
        .filter(|payment| matches!(payment, Payment::Overdue { .. }))
        .count();
    Ok(u32::try_from(count).unwrap_or(u32::MAX))
}

#[cfg(test)]
mod tests;
