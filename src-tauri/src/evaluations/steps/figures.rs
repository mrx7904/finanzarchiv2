//! The bridge from balance to balance and the key figures against the period before.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, params};

use super::{Bridge, Compared, Counted, Figure, Figures, IN_BALANCE, counted};
use crate::balances;
use crate::evaluations::Side;

/// The bridge comes from the series of every account, the bank's balance where it printed one. It leads from balance
/// to balance, so it counts what the balances count: income and spending of an account without an opening, or before
/// it, would stand in it as a difference to the bank that is none.
pub(super) fn bridge(
    conn: &Connection,
    booked: &[Counted],
    series: &balances::Total,
    compared: &Compared,
) -> rusqlite::Result<Bridge> {
    let end_day = compared.to;
    // A day before the start of the calendar stays the first day.
    let start_day = compared.from.checked_sub(1.day()).unwrap_or(compared.from);
    let start = total_on(series, start_day);
    let end = total_on(series, end_day);
    let in_balance: Vec<&Counted> = booked
        .iter()
        .filter(|one| one.day <= end_day && one.in_balance)
        .collect();
    let income: i64 = in_balance
        .iter()
        .filter(|one| one.side == Side::Income)
        .map(|one| one.amount)
        .sum();
    let spending = spending_by_category(&in_balance);
    let moved = moves(conn, compared.from, end_day)?;
    let spent: i64 = spending.iter().map(|(_, _, cents)| cents).sum();
    Ok(Bridge {
        start_day,
        start,
        income,
        spending,
        moves: moved,
        // What the bookings cannot explain, such as a balance the bank printed beside the counted one, is a step of
        // its own.
        difference: end - (start + income - spent + moved),
        end_day,
        end,
    })
}

fn spending_by_category(booked: &[&Counted]) -> Vec<(Option<i64>, Option<String>, i64)> {
    struct Spent {
        name: Option<String>,
        cents: i64,
    }
    let mut by_category: BTreeMap<Option<i64>, Spent> = BTreeMap::new();
    for one in booked.iter().filter(|one| one.side == Side::Spending) {
        by_category
            .entry(one.category)
            .or_insert_with(|| Spent {
                name: one.category_name.clone(),
                cents: 0,
            })
            .cents += one.amount;
    }
    let mut spending: Vec<(Option<i64>, Option<String>, i64)> = by_category
        .into_iter()
        .map(|(id, spent)| (id, spent.name, spent.cents))
        .filter(|(_, _, cents)| *cents != 0)
        .collect();
    spending.sort_by(|a, b| a.0.is_none().cmp(&b.0.is_none()).then(b.2.cmp(&a.2)));
    spending
}

/// The sum of all accounts at the end of a day, from the series of `balances::all`. Zero before the first opening.
fn total_on(total: &balances::Total, day: Date) -> i64 {
    let at = total.partition_point(|(known, _)| *known <= day);
    at.checked_sub(1).map_or(0, |at| total[at].1.value())
}

/// The sum of the moves between own accounts between two days, on the accounts that count in the balance (those with an
/// opening, from its day): zero where both accounts count and the money only went from one to the other, the half that
/// left where the other account has no opening.
fn moves(conn: &Connection, from: Date, to: Date) -> rusqlite::Result<i64> {
    conn.query_row(
        &format!("SELECT coalesce(sum(b.amount_cents), 0) FROM bookings b JOIN accounts a ON a.id = b.account_id
         WHERE b.replaced_by IS NULL AND b.day >= ?1 AND b.day <= ?2
           AND {IN_BALANCE}
           AND EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)"),
        params![from.to_string(), to.to_string()],
        |row| row.get(0),
    )
}

pub(super) fn figures(
    conn: &Connection,
    series: &balances::Total,
    compared: &Compared,
    today: Date,
) -> rusqlite::Result<Figures> {
    let (from, to) = (compared.from, compared.to);
    let (before_from, before_to) = (compared.before_from, compared.before_to);
    let (income, spending) = sides(&counted(conn, from, to)?);
    let (income_before, spending_before) = sides(&counted(conn, before_from, before_to)?);
    let recurring: Vec<i64> = crate::recurring::found(conn, today)?
        .into_iter()
        .filter(|payment| !payment.incoming)
        .flat_map(|payment| payment.bookings)
        .collect();
    Ok(Figures {
        to,
        before_from,
        before_to,
        income: Figure {
            now: income,
            before: income_before,
        },
        spending: Figure {
            now: spending,
            before: spending_before,
        },
        left: Figure {
            now: income - spending,
            before: income_before - spending_before,
        },
        balance: Figure {
            now: total_on(series, to),
            before: total_on(series, before_to),
        },
        fixed: Figure {
            now: fixed(conn, &recurring, from, to)?,
            before: fixed(conn, &recurring, before_from, before_to)?,
        },
        without_document: Figure {
            now: without_document(conn, from, to)?,
            before: without_document(conn, before_from, before_to)?,
        },
    })
}

/// The income and the spending of some bookings, in this order.
pub(super) fn sides(booked: &[Counted]) -> (i64, i64) {
    booked
        .iter()
        .fold((0, 0), |(income, spending), one| match one.side {
            Side::Income => (income + one.amount, spending),
            Side::Spending => (income, spending + one.amount),
        })
}

/// The spending of bookings that belong to a recurring payment, between two days.
fn fixed(conn: &Connection, bookings: &[i64], from: Date, to: Date) -> rusqlite::Result<i64> {
    // A list of numbers is always written. Were it not, no booking would be asked for.
    let ids = serde_json::to_string(bookings).unwrap_or_else(|_| "[]".into());
    conn.query_row(
        "SELECT coalesce(-sum(b.amount_cents), 0) FROM bookings b
         WHERE b.amount_cents < 0 AND b.replaced_by IS NULL AND b.day >= ?1 AND b.day <= ?2 AND b.id IN (SELECT value FROM json_each(?3))",
        params![from.to_string(), to.to_string(), ids],
        |row| row.get(0),
    )
}

/// The spending without a document between two days, as the filter "ohne Beleg" of "Umsätze" finds it.
fn without_document(conn: &Connection, from: Date, to: Date) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT coalesce(-sum(b.amount_cents), 0) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id
         WHERE b.replaced_by IS NULL AND b.amount_cents < 0 AND b.day >= ?1 AND b.day <= ?2
           AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
           AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
           AND b.needs_no_document = 0 AND coalesce(p.needs_no_document, 0) = 0",
        params![from.to_string(), to.to_string()],
        |row| row.get(0),
    )
}
