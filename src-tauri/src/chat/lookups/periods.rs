//! Two periods side by side, and the course over the months of a year. A course over bookings is reckoned by the one
//! function the "Aufstellung" uses (`chat::breakdown::reckon`), so both say the same to the cent.

use rusqlite::Connection;

use super::money::Span;
use super::names::{self, Spellings};
use super::{FoundRow, LookedUp, Step, amount_row, month_name, percent, words};
use crate::chat::Asked;
use crate::chat::breakdown::{self, Course, MonthAmount, MonthMoney, Range};
use crate::directions::{BookingDirection, Direction};
use crate::evaluations::{Part, Side, Sum, Totals};

/// The two spans a comparison asks for. Without a second one it is the same span of the year before, a second month
/// without its year is of the same year, and a second year without its month takes the first month.
fn spans_of(step: &Step, year: i32) -> (Span, Span) {
    let first = Span {
        year,
        month: step.month,
    };
    let other_year = step.other_year.unwrap_or(match step.other_month {
        Some(_) => year,
        None => year - 1,
    });
    let other = Span {
        year: other_year,
        month: step.other_month.or(step.month),
    };
    (first, other)
}

/// The words that name the whole of a side and no category or party.
const THE_WHOLE: [&str; 6] = [
    "ausgaben",
    "einnahmen",
    "saldo",
    "gesamt",
    "insgesamt",
    "alle",
];

/// The words of a category or a party, none where the query only names the whole, such as "Ausgaben".
fn words_of_a_part(query: Option<&str>) -> Vec<String> {
    let wanted = words(query);
    if wanted.iter().all(|word| THE_WHOLE.contains(&word.as_str())) {
        return Vec::new();
    }
    wanted
}

pub(super) fn comparison(conn: &Connection, step: &Step, year: i32) -> rusqlite::Result<LookedUp> {
    let (one, two) = spans_of(step, year);
    // The later span stands first whichever way it was asked, so a change reads forward in time.
    let (first, other) = if (one.year, one.month) < (two.year, two.month) {
        (two, one)
    } else {
        (one, two)
    };
    let (this, that) = (first.totals(conn)?, other.totals(conn)?);
    let wanted = words_of_a_part(step.query.as_deref());
    if wanted.is_empty() {
        return Ok(both_sides(first, other, &this, &that));
    }
    let Some((tool, part)) = named_part(conn, &wanted, &this, &that)? else {
        return Ok(nothing_named());
    };
    let name = part.name.clone().unwrap_or_default();
    let mut found = LookedUp::nothing();
    let side = side_word(part.side);
    let (of_first, of_other) = (
        (first, sum_of(&this, tool, &part)),
        (other, sum_of(&that, tool, &part)),
    );
    side_by_side(&mut found, &format!("{side} {name}"), of_first, of_other);
    keep_compared(&mut found, of_first, of_other);
    for span in [first, other] {
        found.over_bookings.push(asked_of(tool, &name, span));
    }
    Ok(found)
}

/// The category the words name in either span, else the party, with the lookup that names it so.
fn named_part(
    conn: &Connection,
    wanted: &[String],
    this: &Totals,
    that: &Totals,
) -> rusqlite::Result<Option<(&'static str, Part)>> {
    let spellings = Spellings::of(conn)?;
    let by_category = |totals: &Totals| -> Option<Part> {
        totals
            .categories
            .iter()
            .find(|part| {
                part.name
                    .as_deref()
                    .is_some_and(|name| names::named(name, wanted))
            })
            .cloned()
    };
    let by_party = |totals: &Totals| -> Option<Part> {
        totals
            .parties
            .iter()
            .find(|part| match (part.id, part.name.as_deref()) {
                (Some(id), Some(name)) => spellings.names(id, name, wanted),
                _ => false,
            })
            .cloned()
    };
    Ok(match by_category(this).or_else(|| by_category(that)) {
        Some(part) => Some(("kategorie", part)),
        None => by_party(this)
            .or_else(|| by_party(that))
            .map(|part| ("partei", part)),
    })
}

/// The sum of one category or party in the totals of a span, nothing where the span has none of it.
fn sum_of(totals: &Totals, tool: &str, part: &Part) -> Sum {
    let parts = if tool == "kategorie" {
        &totals.categories
    } else {
        &totals.parties
    };
    parts
        .iter()
        .find(|one| one.side == part.side && one.id == part.id)
        .map_or_else(Sum::default, |one| one.sum)
}

fn nothing_named() -> LookedUp {
    LookedUp {
        lines: vec!["Keine passende Kategorie und kein passender Partner.".to_owned()],
        ..LookedUp::nothing()
    }
}

fn side_word(side: Side) -> &'static str {
    match side {
        Side::Income => "Einnahmen",
        Side::Spending => "Ausgaben",
    }
}

fn asked_of(tool: &str, query: &str, span: Span) -> Asked {
    Asked {
        tool: tool.to_owned(),
        query: query.to_owned(),
        year: Some(span.year),
        month: span.month,
        made_at: String::new(),
        sum_then: None,
    }
}

/// Income, spending and what was left of two spans side by side.
fn both_sides(first: Span, other: Span, this: &Totals, that: &Totals) -> LookedUp {
    let mut found = LookedUp::nothing();
    for side in [Side::Income, Side::Spending] {
        side_by_side(
            &mut found,
            side_word(side),
            (first, this.total(side)),
            (other, that.total(side)),
        );
    }
    let left = |totals: &Totals| Sum {
        cents: totals.total(Side::Income).cents - totals.total(Side::Spending).cents,
        count: totals.total(Side::Income).count + totals.total(Side::Spending).count,
    };
    side_by_side(
        &mut found,
        "Saldo",
        (first, left(this)),
        (other, left(that)),
    );
    keep_compared(
        &mut found,
        (first, this.total(Side::Spending)),
        (other, that.total(Side::Spending)),
    );
    found
}

/// The two spans compared as rows, each with its figure; none where neither has a booking.
fn keep_compared(found: &mut LookedUp, first: (Span, Sum), other: (Span, Sum)) {
    let ((first, this), (other, that)) = (first, other);
    if this.count + that.count == 0 {
        return;
    }
    let rows: Vec<FoundRow> = [(first, this), (other, that)]
        .into_iter()
        .map(|(span, sum)| amount_row(span.label(), sum.cents))
        .collect();
    let count = rows.len();
    found.keep_rows(rows, count);
}

/// One line of two spans: both amounts, the difference of the first to the other and its change in percent.
fn side_by_side(found: &mut LookedUp, what: &str, first: (Span, Sum), other: (Span, Sum)) {
    let ((first, this), (other, that)) = (first, other);
    if this.count + that.count == 0 {
        found.line(format!(
            "{what}: keine Buchungen in {} und {}",
            first.label(),
            other.label()
        ));
        return;
    }
    found.empty = false;
    let difference = this.cents - that.cents;
    let (now, before, apart) = (
        found.noted(this.cents),
        found.noted(that.cents),
        found.noted(difference.abs()),
    );
    let more = if difference >= 0 { "mehr" } else { "weniger" };
    let mut line = format!(
        "{what}: {} {now}, {} {before}, Unterschied {apart} ({} {more})",
        first.label(),
        other.label(),
        first.label()
    );
    if let Some(change) = percent(difference, that.cents) {
        let sign = if difference > 0 { "+" } else { "" };
        line.push_str(&format!(", Veränderung {sign}{change}"));
    }
    found.line(line);
}

pub(super) fn course(conn: &Connection, step: &Step, year: i32) -> rusqlite::Result<LookedUp> {
    if words_of_a_part(step.query.as_deref()).is_empty() {
        return Ok(course_of_the_year(
            &Span { year, month: None }.totals(conn)?,
            year,
        ));
    }
    let query = step.query.clone().unwrap_or_default();
    for tool in ["kategorie", "partei"] {
        let asked = asked_of(tool, &query, Span { year, month: None });
        let range = Range::of(&asked);
        if let Some(named) = breakdown::named(conn, &asked, &range)? {
            let months = breakdown::months_of(conn, &named.filter(&range))?;
            let course = breakdown::reckon(&months, named.direction());
            let mut found = LookedUp {
                empty: course.months.is_empty(),
                ..LookedUp::default()
            };
            let title = format!("{} {year}", named.title(&asked));
            course_lines(&mut found, &title, &course);
            found.over_bookings.push(asked);
            return Ok(found);
        }
    }
    Ok(nothing_named())
}

/// Each month of the year with its income and its spending, then the course of each side.
fn course_of_the_year(totals: &Totals, year: i32) -> LookedUp {
    let mut found = LookedUp {
        empty: totals.total(Side::Income).count + totals.total(Side::Spending).count == 0,
        ..LookedUp::default()
    };
    for (at, (income, spending)) in totals.income.iter().zip(&totals.spending).enumerate() {
        if income.count + spending.count == 0 {
            continue;
        }
        let (earned, spent) = (found.noted(income.cents), found.noted(spending.cents));
        found.line(format!(
            "{}: Einnahmen {earned}, Ausgaben {spent}",
            label(&month_of(year, at))
        ));
    }
    found.keep_months(month_rows(&spending_by_month(totals, year)));
    for (side, direction) in [
        (Side::Spending, BookingDirection::Out),
        (Side::Income, BookingDirection::In),
    ] {
        let sums = if side == Side::Income {
            &totals.income
        } else {
            &totals.spending
        };
        let months: Vec<MonthMoney> = sums
            .iter()
            .enumerate()
            .filter(|(_, sum)| sum.count > 0)
            .map(|(at, sum)| MonthMoney {
                month: month_of(year, at),
                count: sum.count,
                income: if side == Side::Income { sum.cents } else { 0 },
                spending: if side == Side::Spending { sum.cents } else { 0 },
            })
            .collect();
        let course = breakdown::reckon(&months, Some(direction));
        summary(&mut found, &format!("{} {year}", side_word(side)), &course);
    }
    found
}

/// `YYYY-MM` of the month at `at` of a year, 0 being January.
fn month_of(year: i32, at: usize) -> String {
    format!("{year:04}-{:02}", at + 1)
}

/// The months of the year its lines name, those with a booking, each with its spending: the course a row shows.
fn spending_by_month(totals: &Totals, year: i32) -> Vec<MonthAmount> {
    totals
        .income
        .iter()
        .zip(&totals.spending)
        .enumerate()
        .filter(|(_, (income, spending))| income.count + spending.count > 0)
        .map(|(at, (_, spending))| MonthAmount {
            month: month_of(year, at),
            count: spending.count,
            cents: spending.cents,
        })
        .collect()
}

/// Each month of a course with its amount, then its summary.
fn course_lines(found: &mut LookedUp, title: &str, course: &Course) {
    for month in &course.months {
        let cents = found.noted(month.cents);
        found.line(format!(
            "{}: {cents} ({} Buchungen)",
            label(&month.month),
            month.count
        ));
    }
    found.keep_months(month_rows(&course.months));
    summary(found, title, course);
}

/// The months as rows, each with its share of the largest month for a bar.
fn month_rows(months: &[MonthAmount]) -> Vec<FoundRow> {
    let largest = months
        .iter()
        .map(|month| month.cents.abs())
        .max()
        .unwrap_or(0);
    months
        .iter()
        .map(|month| FoundRow {
            share: Some(share_of(month.cents, largest)),
            ..amount_row(label(&month.month), month.cents)
        })
        .collect()
}

/// An amount against the largest, both taken without their sign, in whole percent rounded. Against a largest of
/// nothing every amount is nothing.
fn share_of(cents: i64, largest: i64) -> u8 {
    let percent = (cents.abs() * 100 + largest / 2)
        .checked_div(largest)
        .unwrap_or(0)
        .min(100);
    u8::try_from(percent).unwrap_or_default()
}

/// The highest and the lowest month, the mean per month and the sum of a course.
fn summary(found: &mut LookedUp, title: &str, course: &Course) {
    let at = |index: Option<usize>| index.and_then(|index| course.months.get(index));
    let (Some(highest), Some(lowest)) = (at(course.highest), at(course.lowest)) else {
        return;
    };
    let sum = found.noted(course.sum);
    let mean = found.noted(course.mean);
    let (most, least) = (found.noted(highest.cents), found.noted(lowest.cents));
    let side = if course.direction == Direction::In {
        "Einnahmen"
    } else {
        "Ausgaben"
    };
    found.line(format!(
        "{title}: zusammen {sum}, am meisten {} mit {most}, am wenigsten {} mit {least}, im Mittel {mean} je Monat ({side})",
        label(&highest.month),
        label(&lowest.month)
    ));
}

/// "Mai 2026" of `YYYY-MM`.
fn label(month: &str) -> String {
    // A month comes from a stored day or from code, so its year and its month are numbers.
    let year = month
        .get(0..4)
        .and_then(|year| year.parse().ok())
        .unwrap_or(0);
    let at = month.get(5..7).and_then(|at| at.parse().ok()).unwrap_or(1);
    month_name(year, at)
}
