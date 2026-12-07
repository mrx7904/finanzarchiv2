//! The commands of the evaluations: what a period brought, by month, category and party. A command takes a period of
//! whole months (`from` and `to` as `YYYY-MM`), a year being its twelve months. Amounts cross as whole cents (`i32`,
//! a year of a household stays far below its limit) for the charts and as German text for reading, never as a float.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use super::CommandError;
use crate::archive::Opened;
use crate::evaluations::{self, Part, Period, Side, Sum, steps};

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SumRow {
    pub cents: i32,
    pub text: String,
    pub count: u32,
}

/// A category or a party with its sum. `id` null is "Ohne Kategorie" or "Ohne Partei".
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PartRow {
    pub id: Option<u32>,
    pub name: Option<String>,
    pub income: bool,
    pub sum: SumRow,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PeriodRow {
    /// ISO days.
    pub first: String,
    pub last: String,
    /// One per month of the period.
    pub income: Vec<SumRow>,
    pub spending: Vec<SumRow>,
    pub income_total: SumRow,
    pub spending_total: SumRow,
    /// Income minus spending, with the count of both.
    pub balance: SumRow,
    pub categories: Vec<PartRow>,
    pub parties: Vec<PartRow>,
    /// The period before: as many months, just before it.
    pub previous_income: SumRow,
    pub previous_spending: SumRow,
}

/// A group of a chart: one category, or "Übrige" (`rest`), which holds every other one and the spending without one.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GroupRow {
    pub id: Option<u32>,
    pub name: String,
    pub rest: bool,
}

/// A week, Monday to Sunday, cut at the ends of the period.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct WeekRow {
    /// ISO days.
    pub from: String,
    pub to: String,
    pub parts: Vec<i32>,
    pub income: i32,
}

/// A category of spending with its months, the one without a category with `id` null.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GridRowOut {
    pub id: Option<u32>,
    pub name: Option<String>,
    pub months: Vec<i32>,
    /// The spending of the category in the period before, to the same day.
    pub before: i32,
}

/// A step of the bridge: its amount with its sign, and the category it opens.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BridgeStep {
    pub name: String,
    pub cents: i32,
    /// "income", "spending", "moves" or "difference".
    pub kind: String,
    pub category: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BridgeRow {
    pub start_day: String,
    pub start: i32,
    pub steps: Vec<BridgeStep>,
    pub end_day: String,
    pub end: i32,
}

/// A key figure now and in the period before, to the same day.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FigureRow {
    pub now: i32,
    pub before: i32,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct FiguresRow {
    pub to: String,
    /// Where the period before begins and ends.
    pub before_from: String,
    pub before_to: String,
    pub income: FigureRow,
    pub spending: FigureRow,
    pub left: FigureRow,
    pub balance: FigureRow,
    pub fixed: FigureRow,
    pub without_document: FigureRow,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PastRow {
    pub year: i32,
    pub income: i32,
    pub spending: i32,
    pub months: Vec<Vec<i32>>,
    /// Per row of `grid`, and what no row holds last.
    pub categories: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StepsRow {
    /// ISO days.
    pub first: String,
    pub last: String,
    pub groups: Vec<GroupRow>,
    /// Spending per group, one per month of the period.
    pub months: Vec<Vec<i32>>,
    pub month_income: Vec<i32>,
    pub weeks: Vec<WeekRow>,
    pub grid: Vec<GridRowOut>,
    pub bridge: BridgeRow,
    pub figures: FiguresRow,
    /// The five last years with bookings up to the one the period ends in, newest first.
    pub years: Vec<PastRow>,
}

/// The balance at the end of a day.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct DayCents {
    pub day: String,
    pub cents: i32,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AccountDays {
    pub id: u32,
    pub name: String,
    pub days: Vec<DayCents>,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BalanceDaysRow {
    pub accounts: Vec<AccountDays>,
    pub total: Vec<DayCents>,
}

const YEARS_COMPARED: usize = 5;

#[tauri::command(async)]
#[specta::specta]
pub fn evaluation_years(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
) -> Result<Vec<i32>, CommandError> {
    super::read(&reading, &archive, |conn| {
        evaluations::years(conn).map_err(|_| CommandError::internal())
    })
}

#[tauri::command(async)]
#[specta::specta]
pub fn evaluation_period(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    from: String,
    to: String,
) -> Result<PeriodRow, CommandError> {
    let period = period_of(&from, &to)?;
    super::read(&reading, &archive, |conn| period_row(conn, period))
}

#[tauri::command(async)]
#[specta::specta]
pub fn evaluation_steps(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    from: String,
    to: String,
) -> Result<StepsRow, CommandError> {
    let period = period_of(&from, &to)?;
    super::read(&reading, &archive, |conn| {
        steps_row(conn, period, crate::days::local_today())
    })
}

/// `from` and `to` are ISO days.
#[tauri::command(async)]
#[specta::specta]
pub fn balance_days(
    archive: State<'_, Arc<Mutex<Opened>>>,
    reading: State<'_, super::Reading>,
    from: String,
    to: String,
) -> Result<BalanceDaysRow, CommandError> {
    let (first, last) = days_of(&from, &to)?;
    super::read(&reading, &archive, |conn| {
        let (accounts, total) =
            steps::days(conn, first, last).map_err(|_| CommandError::internal())?;
        Ok(BalanceDaysRow {
            accounts: accounts
                .iter()
                .map(|(id, name, balances)| {
                    Ok(AccountDays {
                        id: u32::try_from(*id).map_err(|_| CommandError::internal())?,
                        name: name.clone(),
                        days: day_cents(balances)?,
                    })
                })
                .collect::<Result<_, CommandError>>()?,
            total: day_cents(&total)?,
        })
    })
}

fn days_of(from: &str, to: &str) -> Result<(jiff::civil::Date, jiff::civil::Date), CommandError> {
    let (Ok(first), Ok(last)) = (from.parse(), to.parse()) else {
        return Err(CommandError::refused(
            "Dieser Zeitraum ist kein Zeitraum von Tagen.".into(),
        ));
    };
    Ok((first, last))
}

/// The period of the months `from` to `to` (`YYYY-MM`), refused in German when it is none.
pub fn period_of(from: &str, to: &str) -> Result<Period, CommandError> {
    Period::of_months(from, to).ok_or_else(|| {
        CommandError::refused("Dieser Zeitraum ist kein Zeitraum von Monaten.".into())
    })
}

pub fn period_row(conn: &rusqlite::Connection, period: Period) -> Result<PeriodRow, CommandError> {
    let this = evaluations::period(conn, period).map_err(|_| CommandError::internal())?;
    let before =
        evaluations::period(conn, period.before()).map_err(|_| CommandError::internal())?;
    let income_total = this.total(Side::Income);
    let spending_total = this.total(Side::Spending);
    Ok(PeriodRow {
        first: period.first.to_string(),
        last: period.last.to_string(),
        income: this
            .income
            .iter()
            .map(|sum| sum_row(*sum))
            .collect::<Result<_, _>>()?,
        spending: this
            .spending
            .iter()
            .map(|sum| sum_row(*sum))
            .collect::<Result<_, _>>()?,
        income_total: sum_row(income_total)?,
        spending_total: sum_row(spending_total)?,
        balance: sum_row(Sum {
            cents: income_total.cents - spending_total.cents,
            count: income_total.count + spending_total.count,
        })?,
        categories: this
            .categories
            .into_iter()
            .map(part_row)
            .collect::<Result<_, _>>()?,
        parties: this
            .parties
            .into_iter()
            .map(part_row)
            .collect::<Result<_, _>>()?,
        previous_income: sum_row(before.total(Side::Income))?,
        previous_spending: sum_row(before.total(Side::Spending))?,
    })
}

pub fn steps_row(
    conn: &rusqlite::Connection,
    period: Period,
    today: jiff::civil::Date,
) -> Result<StepsRow, CommandError> {
    let shown = steps::of_period(conn, period, today).map_err(|_| CommandError::internal())?;
    let past = steps::history(conn, &shown, period.last.year(), YEARS_COMPARED)
        .map_err(|_| CommandError::internal())?;
    Ok(StepsRow {
        first: period.first.to_string(),
        last: period.last.to_string(),
        groups: shown
            .groups
            .iter()
            .map(|group| {
                Ok(GroupRow {
                    id: id_of(group.id)?,
                    name: group.name.clone(),
                    rest: group.rest,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        months: shown
            .months
            .iter()
            .map(|month| cents_of(month))
            .collect::<Result<_, _>>()?,
        month_income: cents_of(&shown.month_income)?,
        weeks: shown
            .weeks
            .iter()
            .map(|week| {
                Ok(WeekRow {
                    from: week.from.to_string(),
                    to: week.to.to_string(),
                    parts: cents_of(&week.parts)?,
                    income: cents(week.income)?,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        grid: shown
            .grid
            .iter()
            .map(|row| {
                Ok(GridRowOut {
                    id: id_of(row.id)?,
                    name: row.name.clone(),
                    months: cents_of(&row.months)?,
                    before: cents(row.before)?,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        bridge: bridge_row(&shown.bridge)?,
        figures: figures_row(&shown.figures)?,
        years: past
            .iter()
            .map(past_row)
            .collect::<Result<_, CommandError>>()?,
    })
}

fn bridge_row(bridge: &steps::Bridge) -> Result<BridgeRow, CommandError> {
    Ok(BridgeRow {
        start_day: bridge.start_day.to_string(),
        start: cents(bridge.start)?,
        steps: bridge_steps(bridge)?,
        end_day: bridge.end_day.to_string(),
        end: cents(bridge.end)?,
    })
}

/// The income, each category of spending, then the moves and the difference to the bank where they are not zero.
fn bridge_steps(bridge: &steps::Bridge) -> Result<Vec<BridgeStep>, CommandError> {
    let step = |name: &str, kind: &str, amount: i64| {
        Ok::<_, CommandError>(BridgeStep {
            name: name.to_owned(),
            cents: cents(amount)?,
            kind: kind.to_owned(),
            category: None,
        })
    };
    let mut steps = vec![step("Einnahmen", "income", bridge.income)?];
    for (category, name, spent) in &bridge.spending {
        steps.push(BridgeStep {
            name: name.clone().unwrap_or_else(|| "Ohne Kategorie".into()),
            cents: cents(-spent)?,
            kind: "spending".into(),
            category: id_of(*category)?,
        });
    }
    if bridge.moves != 0 {
        steps.push(step("Umbuchungen", "moves", bridge.moves)?);
    }
    if bridge.difference != 0 {
        steps.push(step(
            "Abweichung zur Bank",
            "difference",
            bridge.difference,
        )?);
    }
    Ok(steps)
}

fn figures_row(figures: &steps::Figures) -> Result<FiguresRow, CommandError> {
    Ok(FiguresRow {
        to: figures.to.to_string(),
        before_from: figures.before_from.to_string(),
        before_to: figures.before_to.to_string(),
        income: figure_row(figures.income)?,
        spending: figure_row(figures.spending)?,
        left: figure_row(figures.left)?,
        balance: figure_row(figures.balance)?,
        fixed: figure_row(figures.fixed)?,
        without_document: figure_row(figures.without_document)?,
    })
}

fn figure_row(figure: steps::Figure) -> Result<FigureRow, CommandError> {
    Ok(FigureRow {
        now: cents(figure.now)?,
        before: cents(figure.before)?,
        text: evaluations::text(figure.now),
    })
}

fn past_row(year: &steps::Past) -> Result<PastRow, CommandError> {
    Ok(PastRow {
        year: i32::from(year.year),
        income: cents(year.income)?,
        spending: cents(year.spending)?,
        months: year
            .months
            .iter()
            .map(|month| cents_of(month))
            .collect::<Result<_, _>>()?,
        categories: cents_of(&year.categories)?,
    })
}

fn day_cents(balances: &[(jiff::civil::Date, i64)]) -> Result<Vec<DayCents>, CommandError> {
    balances
        .iter()
        .map(|(day, balance)| {
            Ok(DayCents {
                day: day.to_string(),
                cents: cents(*balance)?,
            })
        })
        .collect()
}

fn sum_row(sum: Sum) -> Result<SumRow, CommandError> {
    Ok(SumRow {
        cents: i32::try_from(sum.cents).map_err(|_| CommandError::internal())?,
        text: evaluations::text(sum.cents),
        count: sum.count,
    })
}

fn part_row(part: Part) -> Result<PartRow, CommandError> {
    Ok(PartRow {
        id: part
            .id
            .map(|id| u32::try_from(id).map_err(|_| CommandError::internal()))
            .transpose()?,
        name: part.name,
        income: part.side == Side::Income,
        sum: sum_row(part.sum)?,
    })
}

fn cents_of(amounts: &[i64]) -> Result<Vec<i32>, CommandError> {
    amounts.iter().map(|amount| cents(*amount)).collect()
}

/// Whole cents for a chart, refused above the limit of `i32` rather than cut.
fn cents(value: i64) -> Result<i32, CommandError> {
    i32::try_from(value).map_err(|_| CommandError::internal())
}

fn id_of(stored: Option<i64>) -> Result<Option<u32>, CommandError> {
    stored
        .map(|id| u32::try_from(id).map_err(|_| CommandError::internal()))
        .transpose()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_day_the_window_sends_wrong_is_refused_and_no_internal_fault() {
        for (from, to) in [("2026-13-45", "2026-12-31"), ("2026-01-01", "Silvester")] {
            let error = super::days_of(from, to).unwrap_err();
            assert_eq!(error.kind, crate::commands::ErrorKind::Refused);
        }
    }
}
