//! The days around today on one line of time for Start (#89, FA-43): for the days back, what was booked (the balance of
//! all accounts at the end of each day, the bookings that are income or a recurring payment, the documents on the day
//! they came with one line of what the archive did, the spending by category), and for the days ahead only what the
//! recurring payments of #34 make expected, in a type of its own, and the balance that follows from them alone. Nothing
//! else is guessed, and nothing expected is stored or enters an evaluation, a sum of "Umsätze" or the chat.

use std::collections::{BTreeMap, HashSet};

use jiff::ToSpan;
use jiff::civil::Date;
use rusqlite::{Connection, params};

use crate::balances;
use crate::evaluations::{Side, side_of};
use crate::recurring::{self, Recurring};

/// A chart has six grays (#84): the five categories spent on most in the days shown and the rest.
const GROUPS: usize = 6;

/// A booking of a day that Start names: money in, or a payment of a recurring run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub booking: i64,
    pub name: String,
    pub cents: i64,
    pub recurring: bool,
}

/// A document on the day it came, its state and what the archive did with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameIn {
    pub document: i64,
    pub name: String,
    /// "filed", "waiting", "open" or another state of the intake.
    pub state: String,
    pub line: String,
}

/// A day that is past or today: what was booked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookedDay {
    pub day: Date,
    /// The balance of all accounts at the end of the day, none before the first opening.
    pub balance: Option<i64>,
    pub booked: Vec<Booked>,
    pub documents: Vec<CameIn>,
    /// Spending per group, in the order of `StartDays::groups`.
    pub spending: Vec<i64>,
}

/// A payment a recurring run makes expected on a day ahead. Never a booking.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedPayment {
    /// The party of the run, which the window opens with its recurring payment.
    pub party: i64,
    pub name: String,
    pub cents: i64,
    pub incoming: bool,
}

/// A day ahead: what is expected, and the balance that follows from today's and the expected payments alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedDay {
    pub day: Date,
    pub payments: Vec<ExpectedPayment>,
    pub balance: i64,
}

/// A group of the lane of spending: one category, or the rest (`id` None and `rest`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: Option<i64>,
    pub name: String,
    pub rest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartDays {
    pub today: Date,
    /// The balance at the end of today as booked, none without an opening.
    pub balance: Option<i64>,
    pub groups: Vec<Group>,
    /// From `back` days before today to today.
    pub booked: Vec<BookedDay>,
    /// From tomorrow on, `ahead` days.
    pub expected: Vec<ExpectedDay>,
    /// The day the next salary is expected: the first payment ahead of the largest recurring income.
    pub next_salary: Option<Date>,
    /// Until the next salary, whatever the width of the line (#133): what the recurring payments take
    /// out, and the lowest balance they leave with its day. Reckoned from the day after the last known
    /// day, so a payment due since the last statement is not lost; none without a balance.
    pub until_salary: Option<UntilSalary>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UntilSalary {
    pub out: i64,
    pub lowest: i64,
    pub lowest_day: Date,
}

fn day_after(day: Date, days: i64) -> Date {
    day.checked_add(days.days()).unwrap_or(day)
}

/// The payments of the running recurring runs between two days, both included, each on the days its rhythm gives.
pub fn expected_payments(
    runs: &[Recurring],
    from: Date,
    to: Date,
) -> BTreeMap<Date, Vec<ExpectedPayment>> {
    let mut out: BTreeMap<Date, Vec<ExpectedPayment>> = BTreeMap::new();
    for run in runs.iter().filter(|run| !run.ended) {
        let Some(mut next) = run.next else {
            continue;
        };
        let mut times = 0;
        while next <= to && times < 400 {
            if next >= from {
                out.entry(next).or_default().push(ExpectedPayment {
                    party: run.party,
                    name: run.name.clone(),
                    cents: run.cents,
                    incoming: run.incoming,
                });
            }
            times += 1;
            next = run.next.map_or(next, |first| {
                first
                    .checked_add(jiff::Span::new().months(run.rhythm.months() * times))
                    .unwrap_or(next)
            });
        }
    }
    out
}

/// One line of what the archive did with a document, from its state and whether a booking paid it.
fn what_was_done(state: &str, paid: Option<&str>) -> String {
    match (state, paid) {
        ("filed", Some(day)) => format!(
            "abgelegt, bezahlt am {}",
            day.split('-').rev().collect::<Vec<_>>().join(".")
        ),
        ("filed", None) => "abgelegt".to_owned(),
        ("waiting", _) => "wartet auf Prüfung".to_owned(),
        ("failed", _) => "konnte nicht gelesen werden".to_owned(),
        _ => "wird gelesen".to_owned(),
    }
}

/// A booking as the days read it: id, day, cents, party, other side, category, its direction and name, and whether it is a move.
type BookingOfDay = (
    i64,
    String,
    i64,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<String>,
    Option<String>,
    bool,
);

/// The days of Start as of `today`, `back` days back and `ahead` days ahead.
pub fn days(conn: &Connection, today: Date, back: u32, ahead: u32) -> rusqlite::Result<StartDays> {
    let first = day_after(today, -i64::from(back));
    let last = day_after(today, i64::from(ahead));
    let (_, series) = balances::all(conn)?;
    let balance_on = |day: Date| -> Option<i64> {
        let at = series.partition_point(|(known, _)| *known <= day);
        at.checked_sub(1).map(|at| series[at].1.value())
    };
    let runs = recurring::found(conn, today)?;
    let recurring_bookings: HashSet<i64> = runs
        .iter()
        .flat_map(|run| run.bookings.iter().copied())
        .collect();

    // The bookings of the days back: money in and the payments of recurring runs are named, all count in the spending.
    let rows: Vec<BookingOfDay> = conn
        .prepare(
            "SELECT b.id, b.day, b.amount_cents, p.name, b.other_side, iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)), c.direction, c.name,
                EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
             FROM bookings b LEFT JOIN parties p ON p.id = b.party_id LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
             WHERE b.replaced_by IS NULL AND b.day >= ?1 AND b.day <= ?2 ORDER BY b.day, b.id",
        )?
        .query_map(params![first.to_string(), today.to_string()], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?, row.get(6)?, row.get(7)?, row.get(8)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut spent_by_category: BTreeMap<Option<i64>, (Option<String>, i64)> = BTreeMap::new();
    for (_, _, cents, _, _, category, direction, name, moved) in &rows {
        let (side, amount) = side_of(*cents, direction.as_deref());
        if !moved && side == Side::Spending {
            spent_by_category
                .entry(*category)
                .or_insert_with(|| (name.clone(), 0))
                .1 += amount;
        }
    }
    let mut ranked: Vec<(Option<i64>, Option<String>, i64)> = spent_by_category
        .into_iter()
        .map(|(id, (name, cents))| (id, name, cents))
        .collect();
    ranked.sort_by(|a, b| a.0.is_none().cmp(&b.0.is_none()).then(b.2.cmp(&a.2)));
    let mut groups: Vec<Group> = ranked
        .iter()
        .filter(|(id, _, cents)| id.is_some() && *cents > 0)
        .take(GROUPS - 1)
        .map(|(id, name, _)| Group {
            id: *id,
            name: name.clone().unwrap_or_default(),
            rest: false,
        })
        .collect();
    // A rest group whenever a spending falls outside the named ones, also of a category that nets to zero (#135).
    if ranked
        .iter()
        .any(|(id, _, _)| !groups.iter().any(|group| group.id == *id))
    {
        groups.push(Group {
            id: None,
            name: "Übrige".to_owned(),
            rest: true,
        });
    }
    let group_of = |category: Option<i64>| {
        groups
            .iter()
            .position(|group| !group.rest && category.is_some() && group.id == category)
            .unwrap_or(groups.len().saturating_sub(1))
    };

    // The documents on the day they came.
    let documents: Vec<(i64, String, String, String, Option<String>)> = conn
        .prepare(
            "SELECT d.id, coalesce(d.name, d.original_name), d.state, substr(d.imported_at, 1, 10),
                (SELECT min(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id WHERE l.document_id = d.id AND l.undone_at IS NULL)
             FROM documents d WHERE substr(d.imported_at, 1, 10) >= ?1 AND substr(d.imported_at, 1, 10) <= ?2 ORDER BY d.imported_at, d.id",
        )?
        .query_map(params![first.to_string(), today.to_string()], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))?
        .collect::<rusqlite::Result<_>>()?;

    let mut booked = Vec::new();
    let mut day = first;
    while day <= today {
        let iso = day.to_string();
        let mut spending = vec![0; groups.len()];
        let mut named = Vec::new();
        for (id, _, cents, party, other, category, direction, _, moved) in
            rows.iter().filter(|row| row.1 == iso)
        {
            if *moved {
                continue;
            }
            let (side, amount) = side_of(*cents, direction.as_deref());
            if side == Side::Spending
                && let Some(part) = spending.get_mut(group_of(*category))
            {
                *part += amount;
            }
            let recurring = recurring_bookings.contains(id);
            if *cents > 0 || recurring {
                named.push(Booked {
                    booking: *id,
                    name: party
                        .clone()
                        .or_else(|| other.clone())
                        .unwrap_or_else(|| "Buchung".to_owned()),
                    cents: *cents,
                    recurring,
                });
            }
        }
        let came = documents
            .iter()
            .filter(|row| row.3 == iso)
            .map(|(id, name, state, _, paid)| CameIn {
                document: *id,
                name: name.clone(),
                state: state.clone(),
                line: what_was_done(state, paid.as_deref()),
            })
            .collect();
        booked.push(BookedDay {
            day,
            balance: balance_on(day),
            booked: named,
            documents: came,
            spending,
        });
        day = day_after(day, 1);
    }

    // What is expected: the recurring payments alone, from tomorrow on, and the balance they leave.
    let balance = balance_on(today);
    let tomorrow = day_after(today, 1);
    let payments = expected_payments(&runs, tomorrow, last);
    let mut running = balance.unwrap_or(0);
    let mut expected = Vec::new();
    let mut day = tomorrow;
    while day <= last {
        let on_day = payments.get(&day).cloned().unwrap_or_default();
        running += on_day.iter().map(|payment| payment.cents).sum::<i64>();
        expected.push(ExpectedDay {
            day,
            payments: on_day,
            balance: running,
        });
        day = day_after(day, 1);
    }
    let salary = runs
        .iter()
        .filter(|run| run.incoming && !run.ended)
        .max_by_key(|run| run.cents.abs());
    let next_salary = salary.and_then(|run| {
        expected_payments(std::slice::from_ref(run), tomorrow, day_after(today, 400))
            .into_keys()
            .next()
    });
    let until_salary = match (balance, next_salary) {
        (Some(balance), Some(salary)) => {
            let known = recurring::known_until(conn, today)?;
            let from = day_after(known, 1);
            let due = expected_payments(&runs, from, day_after(salary, -1));
            let mut running = balance;
            let mut out = 0;
            let mut lowest = (balance, today);
            for (day, payments) in &due {
                for payment in payments {
                    running += payment.cents;
                    if !payment.incoming {
                        out += payment.cents;
                    }
                }
                if running < lowest.0 {
                    lowest = (running, *day);
                }
            }
            Some(UntilSalary {
                out: -out,
                lowest: lowest.0,
                lowest_day: lowest.1,
            })
        }
        _ => None,
    };
    Ok(StartDays {
        today,
        balance,
        groups,
        booked,
        expected,
        next_salary,
        until_salary,
    })
}

/// The owner's day: today in the time zone of the machine (#140). The day of UTC was yesterday
/// between midnight and one or two in the night, and on New Year's night the new year counted as over.
pub fn local_today() -> jiff::civil::Date {
    jiff::ZonedDateTime::now().date()
}

#[cfg(test)]
mod tests;
