//! The overdue invoices the archive asks about in "Prüfen": did this person pay it?

use jiff::civil::Date;
use rusqlite::{Connection, params};

use super::{
    Invoice, NOT_OTHER, Payer, Transfer, invoice_of, parameters, persons, plus, transfers,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub document: i64,
    pub party: i64,
    pub name: String,
    /// The transfers to the person in the window, the ticked first, then by day.
    pub transfers: Vec<Transfer>,
}

/// The invoices asked about, oldest due day first: overdue for 30 days, no booking of its amount in the days
/// `links::find` looks at, transfers to exactly one private person in its window, and no answer yet (a decision,
/// also an undone one, or "Nein"). An invoice whose booking is asked about waits for that answer first. Nothing is
/// decided here.
pub fn questions(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Asked>> {
    let overdue = long_overdue(conn, today)?;
    if overdue.is_empty() {
        return Ok(Vec::new());
    }
    // A person the archive asks about by itself has no category of a shop.
    let people: Vec<Payer> = persons(conn)?
        .into_iter()
        .filter(|payer| payer.plain)
        .collect();
    if people.is_empty() {
        return Ok(Vec::new());
    }
    let mut asked = Vec::new();
    for document in overdue {
        if is_answered(conn, document)? {
            continue;
        }
        let Some(invoice) = invoice_of(conn, document)? else {
            continue;
        };
        if is_booked(conn, &invoice)? {
            continue;
        }
        let Some((payer, mut transfers)) = only_payer(conn, &people, &invoice)? else {
            continue;
        };
        // Stable: by day inside the ticked and inside the others.
        transfers.sort_by_key(|transfer| !transfer.ticked);
        asked.push(Asked {
            document,
            party: payer.party,
            name: payer.name.clone(),
            transfers,
        });
    }
    Ok(asked)
}

/// The invoices overdue for the days after which the archive asks, the oldest due day first.
fn long_overdue(conn: &Connection, today: Date) -> rusqlite::Result<Vec<i64>> {
    let mut overdue: Vec<(Date, i64)> = crate::invoices::payments(conn, today)?
        .into_iter()
        .filter_map(|(document, payment)| match payment {
            crate::invoices::Payment::Overdue { due }
                if plus(due, parameters::ASK_AFTER_DAYS) <= today =>
            {
                Some((due, document))
            }
            _ => None,
        })
        .collect();
    overdue.sort();
    Ok(overdue.into_iter().map(|(_, document)| document).collect())
}

fn is_answered(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM paid_by WHERE document_id = ?1)
                 OR EXISTS (SELECT 1 FROM field_values WHERE document_id = ?1 AND reader = 'owner' AND field = ?2)
                 OR EXISTS (SELECT 1 FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL)",
        params![document, NOT_OTHER],
        |row| row.get(0),
    )
}

/// Whether a booking of the amount lies in the days of `links::find`: that is the question of "Zahlung zuordnen".
fn is_booked(conn: &Connection, invoice: &Invoice) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM bookings b WHERE b.amount_cents = ?1 AND b.replaced_by IS NULL AND b.day >= ?2 AND b.day <= ?3
                 AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))",
        params![
            -invoice.gross,
            plus(invoice.issued, -crate::links::parameters::DAYS_BEFORE).to_string(),
            plus(invoice.due.max(invoice.issued), crate::links::parameters::DAYS_AFTER).to_string()
        ],
        |row| row.get(0),
    )
}

/// The one person with transfers in the window of the invoice. With two the archive cannot tell who paid.
fn only_payer<'a>(
    conn: &Connection,
    people: &'a [Payer],
    invoice: &Invoice,
) -> rusqlite::Result<Option<(&'a Payer, Vec<Transfer>)>> {
    let mut with_transfers = Vec::new();
    for payer in people {
        let found = transfers(conn, payer.party, invoice)?;
        if !found.is_empty() {
            with_transfers.push((payer, found));
        }
    }
    Ok(match with_transfers.len() {
        1 => with_transfers.pop(),
        _ => None,
    })
}
