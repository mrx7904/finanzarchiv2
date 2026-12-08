//! What the four steps of "Auswertungen" show beside the year (knowledge/decision-evaluations.md): spending by
//! category per month and per week, category by month, the bridge from balance to balance and the key figures against
//! the period before. All of it is of a period of whole months (`Period`), a year being its twelve months and the
//! period before it the year before. The rules of what counts are those of `year`: a booking counts once, a move
//! between own accounts counts in no income or spending and stands in the bridge as its own step.

use std::collections::BTreeMap;

use jiff::ToSpan;
use jiff::civil::{Date, Weekday, date};

use rusqlite::{Connection, params};

use super::{CATEGORY, PIECES, Period, Side, THAT_COUNT, side_of};
use crate::balances;

mod figures;

use figures::{bridge, figures, sides};

/// A chart has six grays: the five largest categories of spending and the rest.
pub const GROUPS: usize = 6;

const MONTHS_OF_A_YEAR: usize = 12;

/// The bookings of account `a` the balances count (`accounts::AFTER_OPENING` for every account at once): its account
/// has an opening, and the booking lies after its day, belongs to its earliest statement, or is on the day an account
/// without statements was opened.
const IN_BALANCE: &str = "(a.opening_day IS NOT NULL AND (b.day > a.opening_day
     OR b.statement_id IN (SELECT id FROM statements s WHERE s.account_id = a.id AND s.opening_day = a.opening_day)
     OR (b.day = a.opening_day AND a.by_hand = 1)))";

/// Whether the booking of a piece `b` of the party `p` has no document: none is linked, and neither the booking nor its
/// party was marked as needing none. An invoice paid from an account without statements has no booking and is a document.
const WITHOUT_DOCUMENT: &str =
    "(NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
     AND coalesce((SELECT x.needs_no_document FROM bookings x WHERE x.id = b.id), 1) = 0
     AND coalesce(p.needs_no_document, 0) = 0)";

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

impl GridRow {
    fn total(&self) -> i64 {
        self.months.iter().sum()
    }
}

/// From the balance before the period to the balance at its last day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bridge {
    /// The end of the day before the first day.
    pub start_day: Date,
    pub start: i64,
    pub income: i64,
    /// Spending per category, the largest first.
    pub spending: Vec<CategorySpent>,
    pub moves: i64,
    /// What the bank printed beside what the bookings sum, so the bridge ends where the balance stands.
    pub difference: i64,
    pub end_day: Date,
    pub end: i64,
}

/// What was spent in a category, as a positive amount. No category is the last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorySpent {
    pub category: Option<i64>,
    pub name: Option<String>,
    pub cents: i64,
}

/// A key figure now and in the period before, to the same day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Figure {
    pub now: i64,
    pub before: i64,
}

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
    /// Spending that is no move, has no linked document and was not marked as needing none.
    pub without_document: Figure,
}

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

/// One year of the comparison of several years.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Past {
    pub year: i16,
    pub income: i64,
    pub spending: i64,
    /// Spending per group of the chosen period, index 0 is January.
    pub months: [Vec<i64>; MONTHS_OF_A_YEAR],
    /// Spending per category of the grid of the chosen period, in its order, and what no row of it holds last.
    pub categories: Vec<i64>,
}

/// A balance at the end of a day, in cents.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayBalance {
    pub day: Date,
    pub cents: i64,
}

/// An account with its balance at the end of each day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountDays {
    pub id: i64,
    pub name: String,
    pub days: Vec<DayBalance>,
}

/// Every account with its days, and the sum of all by day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Days {
    pub accounts: Vec<AccountDays>,
    pub total: Vec<DayBalance>,
}

/// `today` ends a running year.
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

/// `today` ends a running period.
pub fn of_period(conn: &Connection, period: Period, today: Date) -> rusqlite::Result<Steps> {
    let booked = counted(conn, period.first, period.last)?;
    let compared = Compared::of(period, today);
    let booked_before = counted(conn, compared.before_from, compared.before_to)?;
    let grid = grid(period, &booked, &booked_before);
    let groups = groups(&grid, &booked);
    let series = balances::all(conn)?.total;
    Ok(Steps {
        period,
        months: months_by_group(period, &groups, &booked),
        month_income: month_income(period, &booked),
        weeks: weeks(period, &groups, &booked),
        bridge: bridge(conn, &booked, &series, &compared)?,
        figures: figures(conn, &series, &compared, today)?,
        groups,
        grid,
    })
}

/// The weeks of a period by their first and last day, Monday to Sunday, cut at its ends.
pub fn weeks_of(period: Period) -> Vec<Period> {
    let (first, last) = (period.first, period.last);
    let mut weeks = Vec::new();
    let mut from = first;
    while from <= last {
        let to_sunday = i64::from(Weekday::Sunday.to_monday_one_offset())
            - i64::from(from.weekday().to_monday_one_offset());
        // A Sunday past the end of the calendar ends the week at the end of the period.
        let to = from.checked_add(to_sunday.days()).unwrap_or(last).min(last);
        weeks.push(Period {
            first: from,
            last: to,
        });
        let Ok(next) = to.checked_add(1.day()) else {
            break;
        };
        from = next;
    }
    weeks
}

/// The balance of every account and of all at the end of each day between two days, the bank's where it printed one.
pub fn days(conn: &Connection, from: Date, to: Date) -> rusqlite::Result<Days> {
    let balances::Balances { accounts, total } = balances::all(conn)?;
    let within = |day: &Date| *day >= from && *day <= to;
    let accounts = accounts
        .into_iter()
        .map(|account| {
            let days = account
                .days
                .iter()
                .filter(|known| within(&known.day))
                .map(|known| DayBalance {
                    day: known.day,
                    cents: known.shown().value(),
                })
                .collect();
            AccountDays {
                id: account.id,
                name: account.name,
                days,
            }
        })
        .collect();
    let total = total
        .into_iter()
        .filter(|known| within(&known.day))
        .map(|known| DayBalance {
            day: known.day,
            cents: known.sum.value(),
        })
        .collect();
    Ok(Days { accounts, total })
}

/// The last `count` years with bookings up to the year the chosen period ends in, newest first, each grouped as the
/// chosen period is, so a category keeps its gray across the years.
pub fn history(
    conn: &Connection,
    chosen: &Steps,
    year: i16,
    count: usize,
) -> rusqlite::Result<Vec<Past>> {
    super::years(conn)?
        .into_iter()
        .filter_map(|with_bookings| i16::try_from(with_bookings).ok())
        .filter(|with_bookings| *with_bookings <= year)
        .take(count)
        .map(|past_year| past_of(conn, chosen, past_year))
        .collect()
}

#[derive(Debug, Clone)]
struct Counted {
    /// The booking it is of, negative for an invoice paid from an account without statements.
    booking: i64,
    day: Date,
    side: Side,
    /// What it adds to its side, negative for a refund.
    amount: i64,
    category: Option<i64>,
    category_name: Option<String>,
    /// Whether the balances count it: its account has an opening and it lies after it.
    in_balance: bool,
    /// Its booking has no linked document and was not marked, itself or by its party, as needing none, as the filter
    /// "ohne Beleg" of "Umsätze" finds it.
    without_document: bool,
}

/// The bookings that count between two days, both included, moves left out.
fn counted(conn: &Connection, from: Date, to: Date) -> rusqlite::Result<Vec<Counted>> {
    let mut statement = conn.prepare(&format!(
        "SELECT b.day, b.amount_cents, {CATEGORY}, c.direction, c.name,
                coalesce({IN_BALANCE}, 0), b.id, {WITHOUT_DOCUMENT}
         FROM {PIECES} b
         LEFT JOIN accounts a ON a.id = b.account_id
         LEFT JOIN parties p ON p.id = b.party_id
         LEFT JOIN categories c ON c.id = {CATEGORY}
         WHERE {THAT_COUNT}"
    ))?;
    let rows = statement.query_map(params![from.to_string(), to.to_string()], |row| {
        let (day, cents, direction) = (
            row.get::<_, String>(0)?,
            row.get::<_, i64>(1)?,
            row.get::<_, Option<String>>(3)?,
        );
        let (side, amount) = side_of(cents, direction.as_deref());
        // A booking whose stored day is none lies in no month and no week.
        let Ok(day) = day.parse::<Date>() else {
            return Ok(None);
        };
        Ok(Some(Counted {
            booking: row.get(6)?,
            day,
            side,
            amount,
            category: row.get(2)?,
            category_name: row.get(4)?,
            in_balance: row.get(5)?,
            without_document: row.get(7)?,
        }))
    })?;
    rows.filter_map(Result::transpose).collect()
}

/// The days the figures reach, and the days of the period before they are held against.
struct Compared {
    from: Date,
    to: Date,
    before_from: Date,
    before_to: Date,
}

impl Compared {
    fn of(period: Period, today: Date) -> Self {
        let to = period.end(today);
        Self {
            from: period.first,
            to,
            before_from: period.before().first,
            before_to: period.before_end(to),
        }
    }
}

fn month_index(period: Period, day: Date) -> usize {
    // No day lies outside the period: the query asks for its days alone.
    period
        .month_of(day)
        .unwrap_or(0)
        .min(period.months().saturating_sub(1))
}

fn month_income(period: Period, booked: &[Counted]) -> Vec<i64> {
    let mut by_month = vec![0; period.months()];
    for earned in booked.iter().filter(|earned| earned.side == Side::Income) {
        if let Some(month) = by_month.get_mut(month_index(period, earned.day)) {
            *month += earned.amount;
        }
    }
    by_month
}

/// The categories of spending, the largest first. The one without a category stands last in the grid.
fn grid(period: Period, booked: &[Counted], booked_before: &[Counted]) -> Vec<GridRow> {
    let mut by_category: BTreeMap<Option<i64>, GridRow> = BTreeMap::new();
    for spent in booked.iter().filter(|spent| spent.side == Side::Spending) {
        let row = by_category
            .entry(spent.category)
            .or_insert_with(|| GridRow {
                id: spent.category,
                name: spent.category_name.clone(),
                months: vec![0; period.months()],
                before: 0,
            });
        if let Some(month) = row.months.get_mut(month_index(period, spent.day)) {
            *month += spent.amount;
        }
    }
    for spent in booked_before
        .iter()
        .filter(|spent| spent.side == Side::Spending)
    {
        if let Some(row) = by_category.get_mut(&spent.category) {
            row.before += spent.amount;
        }
    }
    let mut rows: Vec<GridRow> = by_category.into_values().collect();
    rows.sort_by(|a, b| {
        a.id.is_none()
            .cmp(&b.id.is_none())
            .then(b.total().cmp(&a.total()))
            .then(a.name.cmp(&b.name))
    });
    rows
}

/// The largest categories by name, and the rest. The spending without a category is never a group of its own.
fn groups(grid: &[GridRow], booked: &[Counted]) -> Vec<Group> {
    let mut groups: Vec<Group> = grid
        .iter()
        .filter(|row| row.id.is_some() && row.total() > 0)
        .take(GROUPS - 1)
        .map(|row| Group {
            id: row.id,
            name: row.name.clone().unwrap_or_default(),
            rest: false,
        })
        .collect();
    // A rest group whenever a spending falls outside the named ones, also one whose category nets to zero: without
    // it its days would land on the last named group.
    let rest_needed = grid
        .iter()
        .any(|row| !groups.iter().any(|group| group.id == row.id) && row.total() != 0)
        || booked.iter().any(|spent| {
            spent.side == Side::Spending
                && !groups
                    .iter()
                    .any(|group| group.id.is_some() && group.id == spent.category)
        });
    if rest_needed {
        groups.push(Group {
            id: None,
            name: "Übrige".to_owned(),
            rest: true,
        });
    }
    groups
}

/// The place of the group a category is charted in: its own, else the last, which is the rest.
fn group_of(groups: &[Group], category: Option<i64>) -> usize {
    groups
        .iter()
        .position(|group| !group.rest && group.id == category && category.is_some())
        .unwrap_or(groups.len().saturating_sub(1))
}

fn months_by_group(period: Period, groups: &[Group], booked: &[Counted]) -> Vec<Vec<i64>> {
    let mut months: Vec<Vec<i64>> = vec![vec![0; groups.len()]; period.months()];
    for spent in booked.iter().filter(|spent| spent.side == Side::Spending) {
        if let Some(part) = months
            .get_mut(month_index(period, spent.day))
            .and_then(|month| month.get_mut(group_of(groups, spent.category)))
        {
            *part += spent.amount;
        }
    }
    months
}

fn weeks(period: Period, groups: &[Group], booked: &[Counted]) -> Vec<Week> {
    let spans = weeks_of(period);
    let mut weeks: Vec<Week> = spans
        .iter()
        .map(|span| Week {
            from: span.first,
            to: span.last,
            parts: vec![0; groups.len()],
            income: 0,
        })
        .collect();
    for one in booked {
        let at = spans
            .partition_point(|span| span.last < one.day)
            .min(weeks.len().saturating_sub(1));
        let Some(week) = weeks.get_mut(at) else {
            continue;
        };
        match one.side {
            Side::Income => week.income += one.amount,
            Side::Spending => {
                if let Some(part) = week.parts.get_mut(group_of(groups, one.category)) {
                    *part += one.amount;
                }
            }
        }
    }
    weeks
}

fn past_of(conn: &Connection, chosen: &Steps, year: i16) -> rusqlite::Result<Past> {
    let booked = counted(conn, date(year, 1, 1), date(year, 12, 31))?;
    let (income, spending) = sides(&booked);
    let mut months: [Vec<i64>; MONTHS_OF_A_YEAR] =
        std::array::from_fn(|_| vec![0; chosen.groups.len()]);
    let mut categories = vec![0; chosen.grid.len() + 1];
    for spent in booked.iter().filter(|spent| spent.side == Side::Spending) {
        // A category of that year the chosen period does not name goes to its rest group, never to a named one.
        // Without a rest group it stands in no month of the chart.
        let group = chosen
            .groups
            .iter()
            .position(|group| !group.rest && group.id.is_some() && group.id == spent.category)
            .or_else(|| chosen.groups.iter().position(|group| group.rest));
        // The month of a day is one of the twelve.
        let month = usize::try_from(spent.day.month() - 1)
            .unwrap_or(0)
            .min(MONTHS_OF_A_YEAR - 1);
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
    Ok(Past {
        year,
        income,
        spending,
        months,
        categories,
    })
}

#[cfg(test)]
mod tests;
