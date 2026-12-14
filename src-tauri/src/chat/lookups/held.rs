//! The lookups of what the archive keeps beside the money of a period: the recurring payments, the balances with the
//! depots, the savings hints and the moves between own accounts.

use jiff::civil::Date;
use rusqlite::Connection;

use super::money::Span;
use super::{FoundRow, LookedUp, amount_row, ids_of, written_in};
use crate::bookings::{Filter, page};
use crate::chat::Source;
use crate::directions::BookingDirection;

const MAX_MOVES_SHOWN: usize = 10;

pub(super) fn recurring(conn: &Connection, today: Date) -> rusqlite::Result<LookedUp> {
    let all = crate::recurring::found(conn, today)?;
    let running: Vec<_> = all.iter().filter(|payment| !payment.ended).collect();
    let mut found = LookedUp {
        empty: running.is_empty(),
        ..LookedUp::default()
    };
    for payment in &running {
        let (amount, year_amount) = (found.noted(payment.cents), found.noted(payment.per_year));
        let mut line = format!(
            "{}: {} {amount}, im Jahr {year_amount}",
            payment.name,
            payment.rhythm.name()
        );
        if let Some(change) = payment.change_text() {
            found.amounts.extend(written_in(&change));
            line.push_str(&format!(", {change}"));
        }
        found.line(line);
        found
            .sources
            .extend(payment.bookings.last().map(|id| Source::Booking(*id)));
    }
    found.keep_rows(
        running
            .iter()
            .map(|payment| amount_row(payment.name.clone(), payment.cents)),
        running.len(),
    );
    Ok(found)
}

pub(super) fn balances(conn: &Connection, today: Date) -> rusqlite::Result<LookedUp> {
    let crate::balances::Balances { accounts, total } = crate::balances::all(conn)?;
    let mut found = LookedUp {
        empty: accounts.is_empty(),
        ..LookedUp::default()
    };
    let mut rows = Vec::new();
    for account in &accounts {
        if let Some(last) = account.days.last() {
            let amount = found.noted(last.shown().value());
            found.line(format!("{} am {}: {amount}", account.name, last.day));
            rows.push(FoundRow {
                day: crate::days::german(last.day),
                label: account.name.clone(),
                amount,
                ..FoundRow::default()
            });
        }
        depot(conn, account, today, &mut found)?;
    }
    if let Some(last) = total.last() {
        let amount = found.noted(last.sum.value());
        found.line(format!("Alle Konten am {}: {amount}", last.day));
    }
    let count = rows.len();
    found.keep_rows(rows, count);
    Ok(found)
}

/// What a depot is worth and what was paid into it, kept apart. Nothing for an account that is no depot.
fn depot(
    conn: &Connection,
    account: &crate::balances::Account,
    today: Date,
    found: &mut LookedUp,
) -> rusqlite::Result<()> {
    let Some(depot) = crate::depot::of(conn, account.id, today)? else {
        return Ok(());
    };
    let paid_in = found.noted(depot.paid_in.value());
    let mut line = format!("Depot {}: eingezahlt {paid_in}", account.name);
    if let Some(value) = depot.value {
        let worth = found.noted(value.worth.value());
        line.push_str(&format!(
            ", Wert {worth} am {}",
            crate::days::german(value.day)
        ));
    }
    if let Some(gain) = crate::depot::gain(conn, account.id)? {
        let cents = found.noted(gain.cents.value());
        line.push_str(&format!(
            ", Gewinn {cents} seit {}",
            crate::days::german(gain.since)
        ));
    }
    found.line(line);
    Ok(())
}

pub(super) fn hints(conn: &Connection, today: Date) -> rusqlite::Result<LookedUp> {
    let hints = crate::hints::found(conn, today)?;
    let mut found = LookedUp {
        empty: hints.is_empty(),
        ..LookedUp::default()
    };
    found.keep_rows(
        hints
            .iter()
            .map(|hint| amount_row(hint.subject.clone(), hint.cents)),
        hints.len(),
    );
    for hint in hints {
        let figure = found.noted(hint.cents);
        found.amounts.extend(written_in(&hint.line));
        found.line(format!(
            "{}: {}, Betrag des Hinweises {figure}",
            hint.subject, hint.line
        ));
        found
            .sources
            .extend(hint.bookings.iter().map(|id| Source::Booking(*id)));
        found
            .sources
            .extend(hint.documents.iter().map(|id| Source::Document(*id)));
    }
    Ok(found)
}

/// The moves between own accounts of a span: the halves that left an account, each with where it went, and their sum.
pub(super) fn moves(conn: &Connection, year: i32, month: Option<i8>) -> rusqlite::Result<LookedUp> {
    let span = Span { year, month };
    let (from, to) = span.days();
    let filter = Filter {
        from: Some(from),
        to: Some(to),
        direction: Some(BookingDirection::Moves),
        ..Filter::default()
    };
    let out: Vec<page::Listed> = page::listed(conn, &filter, u32::MAX, 0)?
        .into_iter()
        .filter(|half| half.cents < 0)
        .collect();
    let mut found = LookedUp {
        empty: out.is_empty(),
        ..LookedUp::default()
    };
    if !out.is_empty() {
        let sum = found.noted(out.iter().map(|half| half.cents).sum());
        found.line(format!(
            "{}: {} Umbuchungen, zusammen {sum}",
            span.label(),
            out.len()
        ));
    }
    for half in out.iter().take(MAX_MOVES_SHOWN) {
        let amount = found.noted(half.cents);
        let to = half
            .party
            .clone()
            .or_else(|| half.other_side.clone())
            .unwrap_or_default();
        found.line(format!(
            "{} von {} an {to}: {amount}",
            half.day, half.account
        ));
        found.sources.push(Source::Booking(half.id));
    }
    found.cut(out.len(), MAX_MOVES_SHOWN);
    found.keep_bookings(conn, &out, ids_of(&out))?;
    Ok(found)
}
