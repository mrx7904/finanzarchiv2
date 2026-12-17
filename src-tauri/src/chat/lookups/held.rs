//! The lookups of what the archive keeps beside the money of a period: the recurring payments, the balances with the
//! depots, the savings hints and the moves between own accounts.

use jiff::civil::Date;
use rusqlite::Connection;

use super::{FoundRow, LookedUp, Span, Step, amount_row, ids_of, written_in};
use crate::bookings::{Filter, page};
use crate::chat::Source;
use crate::directions::BookingDirection;

const MAX_MOVES_SHOWN: usize = 10;

pub(super) fn recurring(conn: &Connection, today: Date) -> rusqlite::Result<LookedUp> {
    let all = crate::recurring::found(conn, today)?;
    let running: Vec<_> = all.iter().filter(|payment| !payment.ended).collect();
    if running.is_empty() {
        return Ok(none("Keine laufende regelmäßige Zahlung.".to_owned()));
    }
    let mut found = LookedUp::default();
    for (what, sums) in [
        ("Laufende Ausgaben", crate::recurring::sums(&all)),
        ("Laufende Eingänge", crate::recurring::incoming_sums(&all)),
    ] {
        if sums.running > 0 {
            let (month, year) = (found.noted(sums.month), found.noted(sums.year));
            let count = found.counted(sums.running);
            found.line(format!(
                "{what}: {count} Zahlungen, im Monat {month}, im Jahr {year}"
            ));
        }
    }
    for payment in &running {
        let amount = found.noted(payment.cents.abs());
        let year_amount = found.noted(payment.per_year.abs());
        let side = if payment.incoming {
            "Eingang"
        } else {
            "Ausgang"
        };
        let mut line = format!(
            "{} ({side}): {} {amount}, im Jahr {year_amount}",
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

/// A lookup whose answer is that the archive holds none of what was asked, said in its one line.
fn none(line: String) -> LookedUp {
    LookedUp {
        lines: vec![line],
        none: true,
        ..LookedUp::nothing()
    }
}

/// The balance of each account and of all at the end of the day the step names, else the last known. A day after
/// the last known reads the last known, and the lines say so.
pub(super) fn balances(conn: &Connection, step: &Step, today: Date) -> rusqlite::Result<LookedUp> {
    let crate::balances::Balances { accounts, total } = crate::balances::all(conn)?;
    let Some(known) = total.last().map(|last| last.day) else {
        return Ok(LookedUp::nothing());
    };
    let asked = balance_day(step, today);
    let day = asked.map_or(known, |asked| asked.min(known));
    let Some(sum) = crate::balances::total_on(&total, day) else {
        return Ok(none(format!(
            "{}: vor der ersten Eröffnung kein Kontostand",
            crate::days::german(day)
        )));
    };
    let mut found = LookedUp::default();
    let mut rows = Vec::new();
    for account in &accounts {
        if let Some(on) = crate::balances::on(&account.days, day) {
            let at = asked.map_or(on.day, |_| day);
            let amount = found.noted(on.shown().value());
            found.line(format!(
                "{} am {}: {amount}",
                account.name,
                crate::days::german(at)
            ));
            rows.push(FoundRow {
                day: crate::days::german(at),
                label: account.name.clone(),
                amount,
                ..FoundRow::default()
            });
        }
        depot(conn, account, asked.map_or(today, |_| day), &mut found)?;
    }
    let amount = found.noted(sum.value());
    found.line(format!(
        "Alle Konten am {}: {amount}",
        crate::days::german(day)
    ));
    if asked.is_some_and(|asked| asked > known) {
        found.line(format!(
            "Nach dem {} ist kein Kontostand bekannt, genannt ist der letzte bekannte.",
            crate::days::german(known)
        ));
    }
    let count = rows.len();
    found.keep_rows(rows, count);
    Ok(found)
}

/// The day whose end a balance is asked for: a day of a month, the last day of a month, or 31 December of a year. A
/// day or a month without a year is of the running year, and a day without a month of the running month. None where
/// the step names no time, or one the calendar does not hold.
fn balance_day(step: &Step, today: Date) -> Option<Date> {
    if step.year.is_none() && step.month.is_none() && step.day.is_none() {
        return None;
    }
    let year = match step.year {
        Some(year) => i16::try_from(year).ok()?,
        None => today.year(),
    };
    let month = match (step.month, step.day, step.year) {
        (Some(month), _, _) => month,
        (None, Some(_), None) => today.month(),
        (None, _, _) => return Date::new(year, 12, 31).ok(),
    };
    let last = Date::new(year, month, 1).ok()?.last_of_month();
    match step.day {
        Some(day) => Date::new(year, month, day.min(last.day())).ok(),
        None => Some(last),
    }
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
    if hints.is_empty() {
        return Ok(none("Kein Sparhinweis.".to_owned()));
    }
    let mut found = LookedUp::default();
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
pub(super) fn moves(conn: &Connection, span: Span) -> rusqlite::Result<LookedUp> {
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
    if out.is_empty() {
        return Ok(none(format!("{}: keine Umbuchung", span.label())));
    }
    let mut found = LookedUp::default();
    let sum = found.noted(out.iter().map(|half| half.cents).sum());
    let count = found.counted(out.len());
    found.line(format!(
        "{}: {count} Umbuchungen, zusammen {sum}",
        span.label()
    ));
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
