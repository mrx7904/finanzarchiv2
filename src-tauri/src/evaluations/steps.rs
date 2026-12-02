//! What the four steps of "Auswertungen" show beside the year (#86, knowledge/decision-evaluations.md): spending by
//! category per month and per week, category by month, the bridge from balance to balance and the key figures against
//! the period before. Since #112 all of it is of a period of whole months (`Period`), a year being its twelve months
//! and the period before it the year before. The rules of what counts are those of `year`: a booking counts once, a move
//! between own accounts counts in no income or spending and stands in the bridge as its own step.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::{Date, Weekday, date};

use super::Period;
use rusqlite::{Connection, params};

use super::{PIECES, Side, side_of};
use crate::balances;

/// A chart has six grays (#84): the five largest categories of spending and the rest.
pub const GROUPS: usize = 6;

/// A booking that counts, with what the steps ask of it.
#[derive(Debug, Clone)]
struct Counted {
    day: Date,
    side: Side,
    /// What it adds to its side, negative for a refund.
    amount: i64,
    category: Option<i64>,
    category_name: Option<String>,
    /// Whether the balances count it (#135): its account has an opening and it lies after it.
    in_balance: bool,
}

/// The bookings of account `a` the balances count (`accounts::AFTER_OPENING` for every account at once): its account
/// has an opening, and the booking lies after its day, belongs to its earliest statement, or is on the day an account
/// without statements was opened.
const IN_BALANCE: &str = "(a.opening_day IS NOT NULL AND (b.day > a.opening_day
     OR b.statement_id IN (SELECT id FROM statements s WHERE s.account_id = a.id AND s.opening_day = a.opening_day)
     OR (b.day = a.opening_day AND a.by_hand = 1)))";

/// The bookings that count between two days, both included, moves left out.
fn counted(conn: &Connection, from: Date, to: Date) -> rusqlite::Result<Vec<Counted>> {
    let mut statement = conn.prepare(&format!(
        "SELECT b.day, b.amount_cents, iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)), c.direction, c.name,
                coalesce({IN_BALANCE}, 0)
         FROM {PIECES} b
         LEFT JOIN accounts a ON a.id = b.account_id
         LEFT JOIN parties p ON p.id = b.party_id
         LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
         WHERE b.replaced_by IS NULL AND (b.whole OR b.amount_cents <> 0)
           AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
           AND b.day >= ?1 AND b.day <= ?2"
    ))?;
    let rows = statement.query_map(params![from.to_string(), to.to_string()], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, Option<i64>>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, bool>(5)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (day, cents, category, direction, category_name, in_balance) = row?;
        let Ok(day) = day.parse::<Date>() else {
            continue;
        };
        let (side, amount) = side_of(cents, direction.as_deref());
        out.push(Counted {
            day,
            side,
            amount,
            category,
            category_name,
            in_balance,
        });
    }
    Ok(out)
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

/// A group of a chart: one category, or the rest of them (`rest`), which also holds the spending without a category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub id: Option<i64>,
    pub name: String,
    pub rest: bool,
}

/// A week of the period: Monday to Sunday, the first and the last cut at the ends of the period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Week {
    pub from: Date,
    pub to: Date,
    /// Spending per group, in the order of the groups.
    pub parts: Vec<i64>,
    pub income: i64,
}

/// A category of spending with the months of the period, the one without a category with `id` None.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridRow {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub months: Vec<i64>,
    /// The spending of the category in the period before, to the same day.
    pub before: i64,
}

/// From the balance before the period to the balance at its last day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridge {
    /// The end of the day before the first day.
    pub start_day: Date,
    pub start: i64,
    pub income: i64,
    /// Spending per category, the largest first, as positive amounts.
    pub spending: Vec<(Option<i64>, Option<String>, i64)>,
    pub moves: i64,
    /// What the bank printed beside what the bookings sum, so the bridge ends where the balance stands.
    pub difference: i64,
    pub end_day: Date,
    pub end: i64,
}

/// A key figure now and in the period before, to the same day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figure {
    pub now: i64,
    pub before: i64,
}

/// The key figures of the band.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Figures {
    /// The last day of the period, or today in a running one.
    pub to: Date,
    /// Where the period before begins and ends (`Period::before`, `Period::before_end`).
    pub before_from: Date,
    pub before_to: Date,
    pub income: Figure,
    pub spending: Figure,
    pub left: Figure,
    pub balance: Figure,
    /// Spending of the recurring payments in the period.
    pub fixed: Figure,
    /// Spending that is no move, has no linked document and was not marked as needing none (#63).
    pub without_document: Figure,
}

/// Everything the steps show beside the key figures.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Steps {
    pub period: Period,
    pub groups: Vec<Group>,
    /// Spending per group, one per month of the period.
    pub months: Vec<Vec<i64>>,
    pub month_income: Vec<i64>,
    pub weeks: Vec<Week>,
    pub grid: Vec<GridRow>,
    pub bridge: Bridge,
    pub figures: Figures,
}

/// The weeks of a period, Monday to Sunday, cut at its ends.
pub fn weeks_of(period: Period) -> Vec<(Date, Date)> {
    let (first, last) = (period.first, period.last);
    let mut weeks = Vec::new();
    let mut from = first;
    while from <= last {
        let to_sunday = i64::from(Weekday::Sunday.to_monday_one_offset())
            - i64::from(from.weekday().to_monday_one_offset());
        let to = from.checked_add(to_sunday.days()).unwrap_or(last).min(last);
        weeks.push((from, to));
        let Ok(next) = to.checked_add(1.day()) else {
            break;
        };
        from = next;
    }
    weeks
}

/// The sum of all accounts at the end of a day, from the series of `balances::all`. Zero before the first opening.
fn total_on(total: &balances::Total, day: Date) -> i64 {
    let at = total.partition_point(|(known, _)| *known <= day);
    at.checked_sub(1).map_or(0, |at| total[at].1.value())
}

/// What the steps of a year show. `today` ends a running year.
pub fn of_year(conn: &Connection, year: i16, today: Date) -> rusqlite::Result<Steps> {
    of_period(
        conn,
        Period {
            first: date(year, 1, 1),
            last: date(year, 12, 31),
        },
        today,
    )
}

/// What the steps of a period show. `today` ends a running period.
pub fn of_period(conn: &Connection, period: Period, today: Date) -> rusqlite::Result<Steps> {
    let (first, last) = (period.first, period.last);
    let count = period.months();
    let index = |day: Date| {
        period
            .month_of(day)
            .unwrap_or(0)
            .min(count.saturating_sub(1))
    };
    let booked = counted(conn, first, last)?;

    // The categories of spending, the largest first, the one without a category in the grid but never a group of its own.
    let mut by_category: BTreeMap<Option<i64>, (Option<String>, Vec<i64>)> = BTreeMap::new();
    let mut month_income = vec![0; count];
    for one in &booked {
        match one.side {
            Side::Income => {
                if let Some(month) = month_income.get_mut(index(one.day)) {
                    *month += one.amount;
                }
            }
            Side::Spending => {
                let entry = by_category
                    .entry(one.category)
                    .or_insert_with(|| (one.category_name.clone(), vec![0; count]));
                if let Some(month) = entry.1.get_mut(index(one.day)) {
                    *month += one.amount;
                }
            }
        }
    }
    let end_day = period.end(today);
    let before_from = period.before().first;
    let before_to = period.before_end(end_day);
    let mut before: BTreeMap<Option<i64>, i64> = BTreeMap::new();
    for one in counted(conn, before_from, before_to)?
        .iter()
        .filter(|one| one.side == Side::Spending)
    {
        *before.entry(one.category).or_default() += one.amount;
    }
    let mut grid: Vec<GridRow> = by_category
        .into_iter()
        .map(|(id, (name, months))| GridRow {
            before: before.get(&id).copied().unwrap_or(0),
            id,
            name,
            months,
        })
        .collect();
    let total = |row: &GridRow| row.months.iter().sum::<i64>();
    grid.sort_by(|a, b| {
        a.id.is_none()
            .cmp(&b.id.is_none())
            .then(total(b).cmp(&total(a)))
            .then(a.name.cmp(&b.name))
    });

    let named: Vec<&GridRow> = grid
        .iter()
        .filter(|row| row.id.is_some() && total(row) > 0)
        .collect();
    let mut groups: Vec<Group> = named
        .iter()
        .take(GROUPS - 1)
        .map(|row| Group {
            id: row.id,
            name: row.name.clone().unwrap_or_default(),
            rest: false,
        })
        .collect();
    // A rest group whenever a spending falls outside the named ones (#135), also one whose category nets to zero: its
    // days landed on the last named group before.
    let rest_needed = grid
        .iter()
        .any(|row| !groups.iter().any(|group| group.id == row.id) && total(row) != 0)
        || booked.iter().any(|one| {
            one.side == Side::Spending
                && !groups
                    .iter()
                    .any(|group| group.id.is_some() && group.id == one.category)
        });
    if rest_needed {
        groups.push(Group {
            id: None,
            name: "Übrige".to_owned(),
            rest: true,
        });
    }
    let group_of = |category: Option<i64>| -> usize {
        groups
            .iter()
            .position(|group| !group.rest && group.id == category && category.is_some())
            .unwrap_or(groups.len().saturating_sub(1))
    };

    let mut months: Vec<Vec<i64>> = vec![vec![0; groups.len()]; count];
    let spans = weeks_of(period);
    let mut weeks: Vec<Week> = spans
        .iter()
        .map(|(from, to)| Week {
            from: *from,
            to: *to,
            parts: vec![0; groups.len()],
            income: 0,
        })
        .collect();
    for one in &booked {
        let week = spans
            .partition_point(|(_, to)| *to < one.day)
            .min(weeks.len().saturating_sub(1));
        match one.side {
            Side::Income => {
                if let Some(week) = weeks.get_mut(week) {
                    week.income += one.amount;
                }
            }
            Side::Spending => {
                let group = group_of(one.category);
                if let Some(part) = months
                    .get_mut(index(one.day))
                    .and_then(|month| month.get_mut(group))
                {
                    *part += one.amount;
                }
                if let Some(part) = weeks
                    .get_mut(week)
                    .and_then(|week| week.parts.get_mut(group))
                {
                    *part += one.amount;
                }
            }
        }
    }

    // The bridge and the balance come from the series of every account, the bank's balance where it printed one.
    let (_, series) = balances::all(conn)?;
    let start_day = first.checked_sub(1.day()).unwrap_or(first);
    let start = total_on(&series, start_day);
    let end = total_on(&series, end_day);
    // The bridge leads from balance to balance, so it counts what the balances count (#135): income and spending of an
    // account without an opening, or before it, stood in it as a made-up difference to the bank.
    let in_period: Vec<&Counted> = booked
        .iter()
        .filter(|one| one.day <= end_day && one.in_balance)
        .collect();
    let income: i64 = in_period
        .iter()
        .filter(|one| one.side == Side::Income)
        .map(|one| one.amount)
        .sum();
    let mut spending: BTreeMap<Option<i64>, (Option<String>, i64)> = BTreeMap::new();
    for one in in_period.iter().filter(|one| one.side == Side::Spending) {
        spending
            .entry(one.category)
            .or_insert_with(|| (one.category_name.clone(), 0))
            .1 += one.amount;
    }
    let mut spending: Vec<(Option<i64>, Option<String>, i64)> = spending
        .into_iter()
        .map(|(id, (name, cents))| (id, name, cents))
        .filter(|(_, _, cents)| *cents != 0)
        .collect();
    spending.sort_by(|a, b| a.0.is_none().cmp(&b.0.is_none()).then(b.2.cmp(&a.2)));
    let moved = moves(conn, first, end_day)?;
    let spent: i64 = spending.iter().map(|(_, _, cents)| cents).sum();
    // What the bookings cannot explain, such as a balance the bank printed beside the counted one, is a step of its own.
    let difference = end - (start + income - spent + moved);

    let figures = figures(
        conn,
        &series,
        (first, end_day),
        (before_from, before_to),
        today,
    )?;

    Ok(Steps {
        period,
        groups,
        months,
        month_income,
        weeks,
        grid,
        bridge: Bridge {
            start_day,
            start,
            income,
            spending,
            moves: moved,
            difference,
            end_day,
            end,
        },
        figures,
    })
}

fn sides(booked: &[Counted]) -> (i64, i64) {
    booked
        .iter()
        .fold((0, 0), |(income, spending), one| match one.side {
            Side::Income => (income + one.amount, spending),
            Side::Spending => (income, spending + one.amount),
        })
}

/// The spending of bookings that belong to a recurring payment, between two days.
fn fixed(conn: &Connection, bookings: &[i64], from: Date, to: Date) -> rusqlite::Result<i64> {
    let ids = serde_json::to_string(bookings).unwrap_or_else(|_| "[]".into());
    conn.query_row(
        "SELECT coalesce(-sum(b.amount_cents), 0) FROM bookings b
         WHERE b.amount_cents < 0 AND b.replaced_by IS NULL AND b.day >= ?1 AND b.day <= ?2 AND b.id IN (SELECT value FROM json_each(?3))",
        params![from.to_string(), to.to_string(), ids],
        |row| row.get(0),
    )
}

/// The spending without a document between two days, as the filter "ohne Beleg" of "Umsätze" finds it (#63).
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

/// The key figures from `now.0` to `now.1`, against those from `before.0` to `before.1`.
fn figures(
    conn: &Connection,
    series: &balances::Total,
    (first, to): (Date, Date),
    (before_first, before_to): (Date, Date),
    today: Date,
) -> rusqlite::Result<Figures> {
    let (income, spending) = sides(&counted(conn, first, to)?);
    let (income_before, spending_before) = sides(&counted(conn, before_first, before_to)?);
    let recurring: Vec<i64> = crate::recurring::found(conn, today)?
        .into_iter()
        .filter(|one| !one.incoming)
        .flat_map(|one| one.bookings)
        .collect();
    Ok(Figures {
        to,
        before_from: before_first,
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
            now: fixed(conn, &recurring, first, to)?,
            before: fixed(conn, &recurring, before_first, before_to)?,
        },
        without_document: Figure {
            now: without_document(conn, first, to)?,
            before: without_document(conn, before_first, before_to)?,
        },
    })
}

/// An account by id and name with its balance at the end of each day.
pub type AccountDays = (i64, String, Vec<(Date, i64)>);

/// Every account with its days, and the sum of all.
pub type Days = (Vec<AccountDays>, Vec<(Date, i64)>);

/// The balance of every account and of all at the end of each day between two days, the bank's where it printed one.
pub fn days(conn: &Connection, from: Date, to: Date) -> rusqlite::Result<Days> {
    let (accounts, total) = balances::all(conn)?;
    let within = |day: &Date| *day >= from && *day <= to;
    let accounts = accounts
        .into_iter()
        .map(|account| {
            let days = account
                .days
                .iter()
                .filter(|known| within(&known.day))
                .map(|known| (known.day, known.shown().value()))
                .collect();
            (account.id, account.name, days)
        })
        .collect();
    let total = total
        .into_iter()
        .filter(|(day, _)| within(day))
        .map(|(day, cents)| (day, cents.value()))
        .collect();
    Ok((accounts, total))
}

/// One year of the comparison of several years (XL).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    pub year: i16,
    pub income: i64,
    pub spending: i64,
    /// Spending per group of the chosen period, index 0 is January.
    pub months: [Vec<i64>; 12],
    /// Spending per category of the grid of the chosen period, in its order, and what no row of it holds last.
    pub categories: Vec<i64>,
}

/// The last `count` years with bookings up to the year the chosen period ends in, newest first, each grouped as the
/// chosen period is, so a category keeps its gray across the years.
pub fn history(
    conn: &Connection,
    chosen: &Steps,
    year: i16,
    count: usize,
) -> rusqlite::Result<Vec<Past>> {
    let years: Vec<i16> = super::years(conn)?
        .into_iter()
        .filter_map(|one| i16::try_from(one).ok())
        .filter(|one| *one <= year)
        .take(count)
        .collect();
    let mut out = Vec::new();
    for one in years {
        let booked = counted(conn, date(one, 1, 1), date(one, 12, 31))?;
        let (income, spending) = sides(&booked);
        let mut months: [Vec<i64>; 12] = std::array::from_fn(|_| vec![0; chosen.groups.len()]);
        let mut categories = vec![0; chosen.grid.len() + 1];
        for spent in booked.iter().filter(|spent| spent.side == Side::Spending) {
            // A category of that year the chosen period does not name goes to its rest group, never to a named one
            // (#135); without a rest group it stands in no month of the chart.
            let group = chosen
                .groups
                .iter()
                .position(|group| !group.rest && group.id.is_some() && group.id == spent.category)
                .or_else(|| chosen.groups.iter().position(|group| group.rest));
            let month = usize::try_from(spent.day.month() - 1).unwrap_or(0).min(11);
            if let Some(part) = group.and_then(|group| months[month].get_mut(group)) {
                *part += spent.amount;
            }
            let row = chosen
                .grid
                .iter()
                .position(|row| row.id == spent.category)
                .unwrap_or(chosen.grid.len());
            if let Some(part) = categories.get_mut(row) {
                *part += spent.amount;
            }
        }
        out.push(Past {
            year: one,
            income,
            spending,
            months,
            categories,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
