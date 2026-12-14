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
use crate::shares::{BetterWhen, Change};

mod overview;

use crate::commands::cents32;
pub use overview::{AccountEndRow, BalanceEndsRow, CategoryShareRow, PaymentMonthRow, RunningRow};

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
    pub kind: BridgeStepKind,
    pub category: Option<u32>,
}

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BridgeStepKind {
    Income,
    Spending,
    Moves,
    /// The difference to the balance the bank printed.
    Difference,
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
    /// From the period before, none from nothing.
    pub change: Option<Change>,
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
    /// "Wofür": the categories of the grid spent on in the period or the one before.
    pub wofuer: Vec<CategoryShareRow>,
    /// The recurring payments of the spending, in whole percent; none without spending.
    pub fixed_percent: Option<i32>,
    pub ends: BalanceEndsRow,
    /// The recurring payments out that run, the dearest first.
    pub running: Vec<RunningRow>,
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
    /// Of `total`, the balance at the end of each week: each Sunday and the last day.
    pub weeks: Vec<DayCents>,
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
        let steps::Days { accounts, total } =
            steps::days(conn, first, last).map_err(|_| CommandError::internal())?;
        Ok(BalanceDaysRow {
            accounts: accounts
                .iter()
                .map(|account| {
                    Ok(AccountDays {
                        id: u32::try_from(account.id).map_err(|_| CommandError::internal())?,
                        name: account.name.clone(),
                        days: day_cents(&account.days)?,
                    })
                })
                .collect::<Result<_, CommandError>>()?,
            weeks: day_cents(&evaluations::ends::week_ends(&total))?,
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
    let beside = overview::beside(conn, period, &shown, today)?;
    Ok(StepsRow {
        wofuer: beside.wofuer,
        fixed_percent: beside.fixed_percent,
        ends: beside.ends,
        running: beside.running,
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
                    income: cents32(week.income)?,
                })
            })
            .collect::<Result<_, CommandError>>()?,
        grid: shown
            .grid
            .iter()
            .map(grid_row)
            .collect::<Result<_, CommandError>>()?,
        bridge: bridge_row(&shown.bridge)?,
        figures: figures_row(&shown.figures)?,
        years: past
            .iter()
            .map(past_row)
            .collect::<Result<_, CommandError>>()?,
    })
}

fn grid_row(row: &steps::GridRow) -> Result<GridRowOut, CommandError> {
    Ok(GridRowOut {
        id: id_of(row.id)?,
        name: row.name.clone(),
        months: cents_of(&row.months)?,
        before: cents32(row.before)?,
    })
}

fn bridge_row(bridge: &steps::Bridge) -> Result<BridgeRow, CommandError> {
    Ok(BridgeRow {
        start_day: bridge.start_day.to_string(),
        start: cents32(bridge.start)?,
        steps: bridge_steps(bridge)?,
        end_day: bridge.end_day.to_string(),
        end: cents32(bridge.end)?,
    })
}

/// The income, each category of spending, then the moves and the difference to the bank where they are not zero.
fn bridge_steps(bridge: &steps::Bridge) -> Result<Vec<BridgeStep>, CommandError> {
    let step = |name: &str, kind: BridgeStepKind, amount: i64| {
        Ok::<_, CommandError>(BridgeStep {
            name: name.to_owned(),
            cents: cents32(amount)?,
            kind,
            category: None,
        })
    };
    let mut steps = vec![step("Einnahmen", BridgeStepKind::Income, bridge.income)?];
    for spent in &bridge.spending {
        steps.push(BridgeStep {
            name: spent
                .name
                .clone()
                .unwrap_or_else(|| "Ohne Kategorie".into()),
            cents: cents32(-spent.cents)?,
            kind: BridgeStepKind::Spending,
            category: id_of(spent.category)?,
        });
    }
    if bridge.moves != 0 {
        steps.push(step("Umbuchungen", BridgeStepKind::Moves, bridge.moves)?);
    }
    if bridge.difference != 0 {
        steps.push(step(
            "Abweichung zur Bank",
            BridgeStepKind::Difference,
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
        income: figure_row(figures.income, BetterWhen::Up)?,
        spending: figure_row(figures.spending, BetterWhen::Down)?,
        left: figure_row(figures.left, BetterWhen::Up)?,
        balance: figure_row(figures.balance, BetterWhen::Up)?,
        fixed: figure_row(figures.fixed, BetterWhen::Down)?,
        without_document: figure_row(figures.without_document, BetterWhen::Down)?,
    })
}

fn figure_row(figure: steps::Figure, better: BetterWhen) -> Result<FigureRow, CommandError> {
    Ok(FigureRow {
        now: cents32(figure.now)?,
        before: cents32(figure.before)?,
        text: evaluations::text(figure.now),
        change: crate::shares::change(figure.now, figure.before, better),
    })
}

fn past_row(year: &steps::Past) -> Result<PastRow, CommandError> {
    Ok(PastRow {
        year: i32::from(year.year),
        income: cents32(year.income)?,
        spending: cents32(year.spending)?,
        months: year
            .months
            .iter()
            .map(|month| cents_of(month))
            .collect::<Result<_, _>>()?,
        categories: cents_of(&year.categories)?,
    })
}

fn day_cents(balances: &[steps::DayBalance]) -> Result<Vec<DayCents>, CommandError> {
    balances
        .iter()
        .map(|known| {
            Ok(DayCents {
                day: known.day.to_string(),
                cents: cents32(known.cents)?,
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
    amounts.iter().map(|amount| cents32(*amount)).collect()
}

fn id_of(stored: Option<i64>) -> Result<Option<u32>, CommandError> {
    stored
        .map(|id| u32::try_from(id).map_err(|_| CommandError::internal()))
        .transpose()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;
    use crate::shares::ChangeTone;

    #[test]
    fn a_key_figure_is_better_up_for_money_in_and_a_balance_and_down_for_money_out() {
        let risen = steps::Figure {
            now: 110,
            before: 100,
        };
        let shown = figures_row(&steps::Figures {
            to: date(2026, 3, 31),
            before_from: date(2025, 1, 1),
            before_to: date(2025, 3, 31),
            income: risen,
            spending: risen,
            left: risen,
            balance: risen,
            fixed: risen,
            without_document: risen,
        })
        .unwrap();
        let tone = |figure: &FigureRow| figure.change.as_ref().map(|change| change.tone);
        assert_eq!(shown.income.change.as_ref().unwrap().text, "+10 %");
        assert_eq!(tone(&shown.income), Some(ChangeTone::Better));
        assert_eq!(tone(&shown.left), Some(ChangeTone::Better));
        assert_eq!(tone(&shown.balance), Some(ChangeTone::Better));
        assert_eq!(tone(&shown.spending), Some(ChangeTone::Worse));
        assert_eq!(tone(&shown.fixed), Some(ChangeTone::Worse));
        assert_eq!(tone(&shown.without_document), Some(ChangeTone::Worse));
    }

    #[test]
    fn a_day_the_window_sends_wrong_is_refused_and_no_internal_fault() {
        for (from, to) in [("2026-13-45", "2026-12-31"), ("2026-01-01", "Silvester")] {
            let error = super::days_of(from, to).unwrap_err();
            assert_eq!(error.kind, crate::commands::ErrorKind::Refused);
        }
    }

    #[test]
    fn a_step_of_the_bridge_crosses_the_border_as_the_word_it_was_sent_as_before() {
        let words = [
            (BridgeStepKind::Income, "income"),
            (BridgeStepKind::Spending, "spending"),
            (BridgeStepKind::Moves, "moves"),
            (BridgeStepKind::Difference, "difference"),
        ];
        for (kind, word) in words {
            assert_eq!(serde_json::to_value(kind).unwrap(), word);
        }
    }
}
