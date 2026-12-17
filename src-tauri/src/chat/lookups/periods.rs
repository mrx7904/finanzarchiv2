//! Two periods side by side, and the course over the months of a period. A course over bookings is reckoned by the one
//! function the "Aufstellung" uses (`chat::breakdown::reckon`), so both say the same to the cent.

use rusqlite::Connection;

use super::choosing::{self, Among, Sides};
use super::money::{Figure, figure_in_words, name_of, side_in_words, side_word};
use super::names::{self, Spellings};
use super::{FoundRow, LookedUp, Span, Step, amount_row, month_name, percent, words};
use crate::chat::breakdown::{self, Course, MonthAmount, MonthMoney, Range};
use crate::chat::calls::AskedBack;
use crate::chat::{Asked, Thing};
use crate::directions::{BookingDirection, Direction};
use crate::evaluations::{Part, Side, Sum, Totals};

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

/// Two spans side by side: `other` is the second `span::periods_of` reckoned.
pub(super) fn comparison(
    conn: &Connection,
    step: &Step,
    one: Span,
    two: Span,
) -> rusqlite::Result<LookedUp> {
    // The later span stands first whichever way it was asked, so a change reads forward in time.
    let (first, other) = if one < two { (two, one) } else { (one, two) };
    let (this, that) = (first.totals(conn)?, other.totals(conn)?);
    let wanted = words_of_a_part(step.query.as_deref());
    if wanted.is_empty() {
        return Ok(both_sides(first, other, &this, &that));
    }
    let ((from, to), (other_from, other_to)) = (first.days(), other.days());
    let over_both = Range {
        from: from.min(other_from),
        to: to.max(other_to),
    };
    let namesakes = Namesakes::of(conn, &wanted, [&this, &that])?;
    let Some(chosen) = named_part(conn, &namesakes, &over_both)? else {
        return Ok(nothing_named());
    };
    let Chosen { tool, part, others } = chosen;
    let name = part.name.clone().unwrap_or_default();
    let mut found = LookedUp::nothing();
    let figure = Figure::Side(part.side);
    let (of_first, of_other) = (
        (first, sum_of(&this, tool, &part)),
        (other, sum_of(&that, tool, &part)),
    );
    let what = format!("{} {name}", side_word(part.side));
    side_by_side(&mut found, figure, &what, [of_first, of_other]);
    keep_compared(&mut found, of_first, of_other);
    if !others.is_empty() {
        found.line(format!(
            "Auch passend: {}. Nenne genauer, welcher gemeint ist.",
            others.join(", ")
        ));
    }
    for span in [first, other] {
        let mut asked = asked_of(tool, &name, span);
        asked.chosen = part.id;
        found.over_bookings.push(asked);
    }
    let query = step.query.as_deref();
    found.asking_back = namesakes.asked_back(conn, query, &this, first)?;
    Ok(found)
}

/// The category or the party a comparison compares, with the lookup that names it so, and what else the words name.
struct Chosen {
    tool: &'static str,
    part: Part,
    /// Each other category or party of the words, with its kind: "Testhaus Süd (Partner)".
    others: Vec<String>,
}

/// The categories and the parties the words name in the totals of one span or of two, each once.
struct Namesakes<'a> {
    categories: Vec<&'a Part>,
    parties: Vec<&'a Part>,
}

impl<'a> Namesakes<'a> {
    fn of<const N: usize>(
        conn: &Connection,
        wanted: &[String],
        totals: [&'a Totals; N],
    ) -> rusqlite::Result<Self> {
        let spellings = Spellings::of(conn)?;
        let categories = each_once(totals.iter().flat_map(|of| &of.categories), |part| {
            part.name
                .as_deref()
                .is_some_and(|name| names::named(name, wanted))
        });
        let parties = each_once(totals.iter().flat_map(|of| &of.parties), |part| {
            match (part.id, part.name.as_deref()) {
                (Some(id), Some(name)) => spellings.names(id, name, wanted),
                _ => false,
            }
        });
        Ok(Self {
            categories,
            parties,
        })
    }

    /// The question back over the categories, else the parties, of the words, each with what it holds in `totals`,
    /// those of `span`. A comparison asks by its later span alone, so the sums of a choice and the months "Auswahl"
    /// reads after a pick are one span. None where a category and a party both hold the words: then both are named.
    /// It has no candidates, so a question that names one of them by its whole name still gets the card: the figures
    /// of the comparison or the course are those of the most booked thing, never of the one the question names.
    fn asked_back(
        &self,
        conn: &Connection,
        query: Option<&str>,
        totals: &Totals,
        span: Span,
    ) -> rusqlite::Result<Option<AskedBack>> {
        let (tool, pool, among) = match (self.categories.is_empty(), self.parties.is_empty()) {
            (false, true) => ("kategorie", &self.categories, Among::Categories),
            (true, false) => ("partei", &self.parties, Among::Parties),
            _ => return Ok(None),
        };
        let candidates = pool
            .iter()
            .filter_map(|part| {
                let thing = match among {
                    Among::Categories => Thing::Category(part.id?),
                    _ => Thing::Party(part.id?),
                };
                let sides = sides_of(totals, tool, part.id);
                Some(choosing::choice_of(thing, name_of(part), sides, Some(span)))
            })
            .collect();
        let candidates = choosing::with_their_categories(conn, candidates)?;
        let asked = choosing::asked_back(query, among, &candidates);
        Ok(asked.map(|asked| AskedBack {
            candidates: Vec::new(),
            ..asked
        }))
    }
}

/// What one category or party holds on both sides in the totals of a span.
fn sides_of(totals: &Totals, tool: &str, id: Option<i64>) -> Sides {
    parts_of(totals, tool)
        .iter()
        .filter(|part| part.id == id)
        .fold(Sides::default(), |mut sides, part| {
            sides.add(part.side, part.sum);
            sides
        })
}

/// Of every category the words name in either span, else of every party, the one with the most bookings over both
/// spans, as the "Aufstellung" chooses.
fn named_part(
    conn: &Connection,
    namesakes: &Namesakes<'_>,
    range: &Range,
) -> rusqlite::Result<Option<Chosen>> {
    let Namesakes {
        categories,
        parties,
    } = namesakes;
    let (tool, pool) = if categories.is_empty() {
        ("partei", &parties)
    } else {
        ("kategorie", &categories)
    };
    let ids: Vec<i64> = pool.iter().filter_map(|part| part.id).collect();
    let id = if categories.is_empty() {
        breakdown::most_booked_party(conn, &ids, range)?
    } else {
        breakdown::most_booked_category(conn, &ids, range)?
    };
    let Some(part) = id.and_then(|id| pool.iter().find(|part| part.id == Some(id))) else {
        return Ok(None);
    };
    let others = categories
        .iter()
        .map(|other| (other, "Kategorie"))
        .chain(parties.iter().map(|other| (other, "Partner")))
        .filter(|(other, _)| !std::ptr::eq(**other, *part))
        .map(|(other, kind)| format!("{} ({kind})", name_of(other)))
        .collect();
    let part = (*part).clone();
    Ok(Some(Chosen { tool, part, others }))
}

/// The parts that match, each category or party once: the first of the later span, so its side is the one it had
/// there.
fn each_once<'a>(
    parts: impl Iterator<Item = &'a Part>,
    matches: impl Fn(&Part) -> bool,
) -> Vec<&'a Part> {
    let mut once: Vec<&Part> = Vec::new();
    for part in parts.filter(|part| matches(part)) {
        if !once.iter().any(|kept| kept.id == part.id) {
            once.push(part);
        }
    }
    once
}

/// The sum of one category or party in the totals of a span, nothing where the span has none of it.
fn sum_of(totals: &Totals, tool: &str, part: &Part) -> Sum {
    parts_of(totals, tool)
        .iter()
        .find(|one| one.side == part.side && one.id == part.id)
        .map_or_else(Sum::default, |one| one.sum)
}

/// The categories or the parties of the totals of a span, as the lookup `tool` names them.
fn parts_of<'a>(totals: &'a Totals, tool: &str) -> &'a [Part] {
    if tool == "kategorie" {
        &totals.categories
    } else {
        &totals.parties
    }
}

fn nothing_named() -> LookedUp {
    LookedUp {
        lines: vec!["Keine passende Kategorie und kein passender Partner.".to_owned()],
        ..LookedUp::nothing()
    }
}

fn asked_of(tool: &str, query: &str, span: Span) -> Asked {
    Span::asked_over_bookings(Some(span), tool, query)
}

/// Income, spending and what was left of two spans side by side.
fn both_sides(first: Span, other: Span, this: &Totals, that: &Totals) -> LookedUp {
    let mut found = LookedUp::nothing();
    for side in [Side::Income, Side::Spending] {
        side_by_side(
            &mut found,
            Figure::Side(side),
            side_word(side),
            [(first, this.total(side)), (other, that.total(side))],
        );
    }
    let left = |totals: &Totals| Sum {
        cents: totals.total(Side::Income).cents - totals.total(Side::Spending).cents,
        count: totals.total(Side::Income).count + totals.total(Side::Spending).count,
    };
    side_by_side(
        &mut found,
        Figure::Balance,
        "Saldo",
        [(first, left(this)), (other, left(that))],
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

/// One line of two spans, the later first: both figures, the difference of the first to the other and its change in
/// percent.
fn side_by_side(found: &mut LookedUp, figure: Figure, what: &str, both: [(Span, Sum); 2]) {
    let [(first, this), (other, that)] = both;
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
    let now = figure_in_words(found, figure, this.cents);
    let before = figure_in_words(found, figure, that.cents);
    let apart = if difference < 0 {
        found.noted_below_nought(difference)
    } else {
        found.noted(difference)
    };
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

pub(super) fn course(conn: &Connection, step: &Step, span: Span) -> rusqlite::Result<LookedUp> {
    let totals = span.totals(conn)?;
    let wanted = words_of_a_part(step.query.as_deref());
    if wanted.is_empty() {
        return Ok(course_of(&totals, span));
    }
    let namesakes = Namesakes::of(conn, &wanted, [&totals])?;
    let asking_back = namesakes.asked_back(conn, step.query.as_deref(), &totals, span)?;
    let query = step.query.clone().unwrap_or_default();
    for tool in ["kategorie", "partei"] {
        let asked = asked_of(tool, &query, span);
        let range = Range::of(&asked);
        if let Some(named) = breakdown::named(conn, &asked, &range)? {
            let months = breakdown::months_of(conn, &named.filter(&range))?;
            let course = breakdown::reckon(&months, named.direction());
            let mut found = LookedUp {
                empty: course.months.is_empty(),
                ..LookedUp::default()
            };
            let title = format!("{} {}", named.title(), span.label());
            course_lines(&mut found, &title, &course);
            found.over_bookings.push(asked);
            found.asking_back = asking_back;
            return Ok(found);
        }
    }
    Ok(nothing_named())
}

/// Each month of the span with its income and its spending, then the course of each side.
fn course_of(totals: &Totals, span: Span) -> LookedUp {
    let mut found = LookedUp {
        empty: totals.total(Side::Income).count + totals.total(Side::Spending).count == 0,
        ..LookedUp::default()
    };
    for (at, (income, spending)) in totals.income.iter().zip(&totals.spending).enumerate() {
        if income.count + spending.count == 0 {
            continue;
        }
        let earned = side_in_words(&mut found, Figure::Side(Side::Income), income.cents);
        let spent = side_in_words(&mut found, Figure::Side(Side::Spending), spending.cents);
        found.line(format!("{}: {earned}, {spent}", label(&span.month_at(at))));
    }
    found.keep_months(month_rows(&spending_by_month(totals, span)));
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
                month: span.month_at(at),
                count: sum.count,
                income: if side == Side::Income { sum.cents } else { 0 },
                spending: if side == Side::Spending { sum.cents } else { 0 },
            })
            .collect();
        let course = breakdown::reckon(&months, Some(direction));
        summary(
            &mut found,
            &format!("{} {}", side_word(side), span.label()),
            &course,
        );
    }
    found
}

/// The months of the span its lines name, those with a booking, each with its spending: the course a row shows.
fn spending_by_month(totals: &Totals, span: Span) -> Vec<MonthAmount> {
    totals
        .income
        .iter()
        .zip(&totals.spending)
        .enumerate()
        .filter(|(_, (income, spending))| income.count + spending.count > 0)
        .map(|(at, (_, spending))| MonthAmount {
            month: span.month_at(at),
            count: spending.count,
            cents: spending.cents,
        })
        .collect()
}

/// Each month of a course with its amount, then its summary.
fn course_lines(found: &mut LookedUp, title: &str, course: &Course) {
    let figure = figure_of(course);
    for month in &course.months {
        let cents = figure_in_words(found, figure, month.cents);
        let count = found.counted_as(month.count, "Buchung", "Buchungen");
        found.line(format!("{}: {cents} ({count})", label(&month.month)));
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
    let figure = figure_of(course);
    let sum = figure_in_words(found, figure, course.sum);
    let mean = figure_in_words(found, figure, course.mean);
    let most = figure_in_words(found, figure, highest.cents);
    let least = figure_in_words(found, figure, lowest.cents);
    let side = figure.word();
    found.line(format!(
        "{title}: zusammen {sum}, am meisten {} mit {most}, am wenigsten {} mit {least}, im Mittel {mean} je Monat ({side})",
        label(&highest.month),
        label(&lowest.month)
    ));
}

/// The side a course counts on.
fn figure_of(course: &Course) -> Figure {
    if course.direction == Direction::In {
        Figure::Side(Side::Income)
    } else {
        Figure::Side(Side::Spending)
    }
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
