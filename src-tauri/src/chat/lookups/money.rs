//! The lookups of money in and out: of a year or a month, of a category, of a party, the bookings found by words and
//! the largest of a period. Each counts as "Auswertungen" does (knowledge/decision-evaluations.md).

use rusqlite::Connection;

use super::names::{self, Spellings};
use super::{LookedUp, ROWS_KEPT, Step, amount_row, ids_of, month_name, percent, words};
use crate::bookings::page::Listed;
use crate::bookings::{Filter, PartyFilter, page};
use crate::chat::Source;
use crate::directions::BookingDirection;
use crate::evaluations::{self, Part, Period, Side, Sum, Totals};

const MAX_CATEGORIES_OF_A_YEAR: usize = 5;
const MAX_BOOKINGS_SHOWN: usize = 10;
/// How many of the largest a lookup gives when the model names no count.
pub(super) const LARGEST_BY_DEFAULT: u8 = 5;

/// A year, or a month of it, as a lookup reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    pub(super) year: i32,
    pub(super) month: Option<i8>,
}

impl Span {
    /// "2026" or "Mai 2026".
    pub(super) fn label(self) -> String {
        match self.month {
            Some(month) => month_name(self.year, month),
            None => self.year.to_string(),
        }
    }

    /// The totals of the span, nothing for a span the calendar does not hold.
    pub(super) fn totals(self, conn: &Connection) -> rusqlite::Result<Totals> {
        let Some(month) = self.month else {
            return evaluations::year(conn, self.year);
        };
        let at = format!("{:04}-{month:02}", self.year);
        match Period::of_months(&at, &at) {
            Some(period) => evaluations::period(conn, period),
            None => evaluations::year(conn, i32::MIN),
        }
    }

    /// Its first and last day, as ISO days compared as text.
    pub(super) fn days(self) -> (String, String) {
        match self.month {
            // No month has a later day than the 31st.
            Some(month) => (
                format!("{:04}-{month:02}-01", self.year),
                format!("{:04}-{month:02}-31", self.year),
            ),
            None => (
                format!("{:04}-01-01", self.year),
                format!("{:04}-12-31", self.year),
            ),
        }
    }
}

fn side_word(side: Side) -> &'static str {
    match side {
        Side::Income => "Einnahmen",
        Side::Spending => "Ausgaben",
    }
}

/// A lookup of income and spending with their three amounts noted, empty where neither has a booking.
fn in_and_out(span: Span, income: Sum, spending: Sum) -> LookedUp {
    let mut found = LookedUp {
        empty: income.count + spending.count == 0,
        ..LookedUp::default()
    };
    let (earned, spent, left) = (
        found.noted(income.cents),
        found.noted(spending.cents),
        found.noted(income.cents - spending.cents),
    );
    found.line(format!(
        "{}: Einnahmen {earned} ({} Buchungen), Ausgaben {spent} ({} Buchungen), Saldo {left}",
        span.label(),
        income.count,
        spending.count
    ));
    found
}

pub(super) fn income_and_spending(
    conn: &Connection,
    year: i32,
    month: Option<i8>,
) -> rusqlite::Result<LookedUp> {
    let span = Span { year, month };
    let totals = span.totals(conn)?;
    let mut found = in_and_out(
        span,
        totals.total(Side::Income),
        totals.total(Side::Spending),
    );
    if month.is_none() {
        let spending = largest_first(&totals.categories, Side::Spending);
        for part in spending.iter().take(MAX_CATEGORIES_OF_A_YEAR) {
            let cents = found.noted(part.sum.cents);
            found.line(format!("Ausgaben {}: {cents}", name_of(part)));
        }
        found.cut(spending.len(), MAX_CATEGORIES_OF_A_YEAR);
        found.keep_rows(
            spending
                .iter()
                .take(MAX_CATEGORIES_OF_A_YEAR)
                .map(|part| amount_row(name_of(part), part.sum.cents)),
            spending.len(),
        );
    }
    Ok(found)
}

fn name_of(part: &Part) -> String {
    part.name
        .clone()
        .unwrap_or_else(|| "Ohne Kategorie".to_owned())
}

/// The parts of one side, the largest first.
fn largest_first(parts: &[Part], side: Side) -> Vec<&Part> {
    let mut of_side: Vec<&Part> = parts.iter().filter(|part| part.side == side).collect();
    of_side.sort_by_key(|part| std::cmp::Reverse(part.sum.cents));
    of_side
}

pub(super) fn category(conn: &Connection, step: &Step, year: i32) -> rusqlite::Result<LookedUp> {
    let span = Span {
        year,
        month: step.month,
    };
    let totals = span.totals(conn)?;
    let wanted = words(step.query.as_deref());
    let matching: Vec<&Part> = totals
        .categories
        .iter()
        .filter(|part| {
            part.name
                .as_deref()
                .is_some_and(|name| names::named(name, &wanted))
        })
        .collect();
    let mut found = parts_found(span, &totals, &matching);
    let listed = bookings_of_parts(conn, span, &matching, |filter, id| Filter {
        category: Some(id),
        ..filter
    })?;
    found.keep_bookings(conn, &listed, ids_of(&listed))?;
    let parties = parties_also_named(conn, &totals, &wanted)?;
    if !found.empty && !parties.is_empty() {
        found.line(format!(
            "Auch Partner heißen so: {}. Kann einer gemeint sein, schlage ihn mit partei nach und nenne beide.",
            parties.join(", ")
        ));
    }
    if found.empty {
        found.line(format!(
            "Keine passende Kategorie. {}",
            known_categories(conn)?
        ));
    }
    Ok(found)
}

/// The names the owner sees and the lookup matches, not the keys of the rules.
fn known_categories(conn: &Connection) -> rusqlite::Result<String> {
    let known: Vec<String> = conn
        .prepare("SELECT name FROM categories ORDER BY direction, position, id")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(format!("Bekannte Kategorien: {}", known.join(", ")))
}

/// The parties of the period whose name or spelling holds the words a category was asked by, so a word with two
/// readings is not taken for one.
fn parties_also_named(
    conn: &Connection,
    totals: &Totals,
    wanted: &[String],
) -> rusqlite::Result<Vec<String>> {
    let spellings = Spellings::of(conn)?;
    Ok(totals
        .parties
        .iter()
        .filter_map(|part| match (part.id, part.name.as_deref()) {
            (Some(id), Some(name)) if spellings.names(id, name, wanted) => Some(name.to_owned()),
            _ => None,
        })
        .collect())
}

pub(super) fn party(conn: &Connection, step: &Step, year: i32) -> rusqlite::Result<LookedUp> {
    let span = Span {
        year,
        month: step.month,
    };
    let totals = span.totals(conn)?;
    let wanted = words(step.query.as_deref());
    let spellings = Spellings::of(conn)?;
    let matching: Vec<&Part> = totals
        .parties
        .iter()
        .filter(|part| match (part.id, part.name.as_deref()) {
            (Some(id), Some(name)) => spellings.names(id, name, &wanted),
            _ => false,
        })
        .collect();
    let mut found = parts_found(span, &totals, &matching);
    let listed = bookings_of_parts(conn, span, &matching, |filter, id| Filter {
        party: Some(PartyFilter::Of(id)),
        ..filter
    })?;
    found.keep_bookings(conn, &listed, ids_of(&listed))?;
    if found.empty {
        let near = names::nearest(
            largest_first(&totals.parties, Side::Spending)
                .into_iter()
                .chain(largest_first(&totals.parties, Side::Income))
                .filter_map(|part| part.name.as_deref()),
            &wanted,
        );
        if !near.is_empty() {
            found.line(format!(
                "Kein passender Partner. Ähnliche Namen: {}",
                near.join(", ")
            ));
        }
    }
    Ok(found)
}

/// The categories or the parties found, each with its sum and its share of its side in the span.
fn parts_found(span: Span, totals: &Totals, matching: &[&Part]) -> LookedUp {
    let mut found = LookedUp {
        empty: matching.is_empty(),
        ..LookedUp::default()
    };
    for part in matching {
        let cents = found.noted(part.sum.cents);
        let side = side_word(part.side);
        let mut line = format!(
            "{} {side} {}: {cents} in {} Buchungen",
            span.label(),
            name_of(part),
            part.sum.count
        );
        if let Some(share) = percent(part.sum.cents, totals.total(part.side).cents) {
            line.push_str(&format!(", {share} aller {side}"));
        }
        found.line(line);
    }
    found
}

/// The bookings that make the parts, as "Umsätze" opens a figure of "Auswertungen": in the span, on the side the
/// part counts on, narrowed to the part by its id. Newest first, each once.
fn bookings_of_parts(
    conn: &Connection,
    span: Span,
    parts: &[&Part],
    narrowed: impl Fn(Filter, i64) -> Filter,
) -> rusqlite::Result<Vec<Listed>> {
    let (from, to) = span.days();
    let mut bookings: Vec<Listed> = Vec::new();
    for part in parts {
        let Some(id) = part.id else {
            continue;
        };
        let on_side = Filter {
            from: Some(from.clone()),
            to: Some(to.clone()),
            direction: Some(direction_of(part.side)),
            ..Filter::default()
        };
        bookings.extend(page::listed(conn, &narrowed(on_side, id), u32::MAX, 0)?);
    }
    bookings.sort_by(|a, b| (&b.day, b.id).cmp(&(&a.day, a.id)));
    bookings.dedup_by_key(|booking| booking.id);
    Ok(bookings)
}

/// The direction of "Umsätze" that finds the bookings counted on a side: a refund in a category of spending is
/// found under "out", as it is counted there.
fn direction_of(side: Side) -> BookingDirection {
    match side {
        Side::Income => BookingDirection::In,
        Side::Spending => BookingDirection::Out,
    }
}

pub(super) fn bookings(conn: &Connection, step: &Step) -> rusqlite::Result<LookedUp> {
    let hits = super::booking_hits(conn, step.query.as_deref(), step.year, step.month)?;
    let mut found = LookedUp {
        empty: hits.is_empty(),
        ..LookedUp::default()
    };
    // Moves between own accounts are no money in or out, as in the "Aufstellung".
    let sum: i64 = hits
        .iter()
        .filter(|hit| !hit.moved)
        .map(|hit| hit.cents)
        .sum();
    if !hits.is_empty() {
        let total = found.noted(sum);
        found.line(format!("{} Buchungen, zusammen {total}", hits.len()));
    } else {
        found.line(format!(
            "Keine Buchung mit diesen Wörtern. {}",
            known_categories(conn)?
        ));
    }
    for hit in hits.iter().take(MAX_BOOKINGS_SHOWN) {
        let amount = found.noted(hit.cents);
        found.line(format!("{} {}: {amount}", hit.day, hit.party));
        found.sources.push(Source::Booking(hit.id));
    }
    found.cut(hits.len(), MAX_BOOKINGS_SHOWN);
    others_of_the_one_party(conn, step, &hits, &mut found)?;
    // The hits stand newest first, as "Umsätze" lists them.
    let shown = Filter {
        bookings: Some(hits.iter().take(ROWS_KEPT).map(|hit| hit.id).collect()),
        ..Filter::default()
    };
    let listed = page::listed(conn, &shown, u32::MAX, 0)?;
    found.keep_bookings(conn, &listed, hits.iter().map(|hit| hit.id).collect())?;
    Ok(found)
}

/// The other bookings of the one party the bookings found belong to, in their period: the words may stand on some
/// bookings of a matter and not on the others. None for bookings of every year or of several parties.
fn others_of_the_one_party(
    conn: &Connection,
    step: &Step,
    hits: &[super::BookingHit],
    found: &mut LookedUp,
) -> rusqlite::Result<()> {
    let (Some(year), Some(party)) = (step.year, hits.first().and_then(|hit| hit.party_id)) else {
        return Ok(());
    };
    let of_the_words: i64 = hits.iter().map(|hit| hit.cents).sum();
    let side = if of_the_words > 0 {
        Side::Income
    } else {
        Side::Spending
    };
    if hits
        .iter()
        .any(|hit| hit.party_id != Some(party) || hit.moved)
    {
        return Ok(());
    }
    let totals = Span {
        year,
        month: step.month,
    }
    .totals(conn)?;
    let Some(part) = totals
        .parties
        .iter()
        .find(|part| part.id == Some(party) && part.side == side)
    else {
        return Ok(());
    };
    // More bookings than the type counts are more than any party has.
    let shown = u32::try_from(hits.len()).unwrap_or(u32::MAX);
    let others = part.sum.count.saturating_sub(shown);
    if others > 0 {
        let (rest, whole) = (
            found.noted(part.sum.cents - of_the_words.abs()),
            found.noted(part.sum.cents),
        );
        found.line(format!(
            "Dazu {others} Buchungen von {} ohne diese Wörter: {rest}, alle zusammen {whole}",
            name_of(part)
        ));
    }
    Ok(())
}

/// The largest spending of a span: its bookings, its parties or its categories, as many as asked.
pub(super) fn largest(conn: &Connection, step: &Step, year: i32) -> rusqlite::Result<LookedUp> {
    let span = Span {
        year,
        month: step.month,
    };
    let count = usize::from(step.count.unwrap_or(LARGEST_BY_DEFAULT));
    match step.what.as_deref() {
        Some("parteien") => Ok(largest_parts(
            span,
            &span.totals(conn)?.parties,
            count,
            "Partner",
        )),
        Some("kategorien") => Ok(largest_parts(
            span,
            &span.totals(conn)?.categories,
            count,
            "Kategorien",
        )),
        _ => largest_bookings(conn, span, count),
    }
}

fn largest_parts(span: Span, parts: &[Part], count: usize, of: &str) -> LookedUp {
    let spending = largest_first(parts, Side::Spending);
    let whole: i64 = spending.iter().map(|part| part.sum.cents).sum();
    let mut found = LookedUp {
        empty: spending.is_empty(),
        ..LookedUp::default()
    };
    found.line(format!("Die größten Ausgaben {} nach {of}:", span.label()));
    for (at, part) in spending.iter().take(count).enumerate() {
        let cents = found.noted(part.sum.cents);
        let share = percent(part.sum.cents, whole).unwrap_or_default();
        found.line(format!("{}. {}: {cents}, {share}", at + 1, name_of(part)));
    }
    found.cut(spending.len(), count);
    found.keep_rows(
        spending
            .iter()
            .take(count)
            .map(|part| amount_row(name_of(part), part.sum.cents)),
        spending.len(),
    );
    found
}

fn largest_bookings(conn: &Connection, span: Span, count: usize) -> rusqlite::Result<LookedUp> {
    let (from, to) = span.days();
    let filter = Filter {
        from: Some(from),
        to: Some(to),
        direction: Some(BookingDirection::Out),
        ..Filter::default()
    };
    let mut out: Vec<page::Listed> = page::listed(conn, &filter, u32::MAX, 0)?
        .into_iter()
        .filter(|booking| booking.cents < 0)
        .collect();
    out.sort_by_key(|booking| (booking.cents, booking.id));
    let mut found = LookedUp {
        empty: out.is_empty(),
        ..LookedUp::default()
    };
    found.line(format!(
        "Die größten Ausgaben {} nach Buchungen:",
        span.label()
    ));
    for (at, booking) in out.iter().take(count).enumerate() {
        let amount = found.noted(booking.cents);
        let who = booking
            .party
            .clone()
            .or_else(|| booking.other_side.clone())
            .unwrap_or_default();
        found.line(format!("{}. {} {who}: {amount}", at + 1, booking.day));
        found.sources.push(Source::Booking(booking.id));
    }
    found.cut(out.len(), count);
    out.truncate(count);
    found.keep_bookings(conn, &out, ids_of(&out))?;
    Ok(found)
}
