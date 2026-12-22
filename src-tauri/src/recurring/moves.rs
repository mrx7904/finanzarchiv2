//! Moves that keep a rhythm: a standing order from the current account to the savings account or a savings plan into a
//! depot. `found` leaves them out, since a move is no spending. For what an account has left they count: the money
//! goes. Found by the same chains, by the account they go to instead of a party.

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::Connection;

use super::{Paid, Payment, Recurring, chains, recurring_of};

/// A regular move out of an account. The `party` of its run is 0: a move has none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegularMove {
    pub from: i64,
    pub run: Recurring,
}

/// What a half without its other half goes to: an own account outside the archive.
const OUTSIDE: &str = "Eigenes Konto";

/// The regular moves out of the accounts `of` into any other account. A move between two of them leaves nothing, and a
/// move in is not foreseen: money the owner fetches when it is needed is not money that comes by itself.
pub fn regular_moves(
    conn: &Connection,
    of: &[i64],
    until: Date,
) -> rusqlite::Result<Vec<RegularMove>> {
    let mut by_way: BTreeMap<(i64, Option<i64>), Paid> = BTreeMap::new();
    let mut statement = conn.prepare(
        "SELECT b.id, b.day, b.amount_cents, b.account_id, o.account_id, a.name
         FROM booking_pairs m
         JOIN bookings b ON b.id = m.out_booking
         LEFT JOIN bookings o ON o.id = m.in_booking
         LEFT JOIN accounts a ON a.id = o.account_id
         WHERE m.undone_at IS NULL AND b.replaced_by IS NULL AND b.amount_cents < 0
         ORDER BY b.day, b.id",
    )?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let (from, to): (i64, Option<i64>) = (row.get(3)?, row.get(4)?);
        if !of.contains(&from) || to.is_some_and(|to| of.contains(&to)) {
            continue;
        }
        // A booking whose stored day is none belongs to no rhythm.
        let Ok(day) = row.get::<_, String>(1)?.parse::<Date>() else {
            continue;
        };
        let name: Option<String> = row.get(5)?;
        let paid = by_way.entry((from, to)).or_insert_with(|| Paid {
            name: name.unwrap_or_else(|| OUTSIDE.to_owned()),
            payments: Vec::new(),
            ids: Vec::new(),
        });
        paid.payments.push(Payment {
            day,
            cents: row.get(2)?,
        });
        paid.ids.push(row.get(0)?);
    }
    Ok(by_way
        .iter()
        .flat_map(|((from, _), paid)| {
            chains(&paid.payments).into_iter().map(|chain| RegularMove {
                from: *from,
                run: recurring_of((0, false), paid, &chain, until),
            })
        })
        .collect())
}
