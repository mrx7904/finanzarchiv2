//! The lookups of money in and out: of a period, of a category, of a party and the largest of a period. Each counts
//! as "Auswertungen" does (knowledge/decision-evaluations.md).

use rusqlite::Connection;

use super::choosing::{self, Among};
use super::names::{self, Spellings};
use super::{LookedUp, Span, Step, Tool, amount_row, ids_of, none_within, percent, words};
use crate::bookings::page::Listed;
use crate::bookings::{Filter, PartyFilter, page};
use crate::chat::{Source, Thing};
use crate::directions::BookingDirection;
use crate::evaluations::{Part, Side, Sum, Totals};

const MAX_CATEGORIES_OF_A_YEAR: usize = 5;
/// How many of the largest a lookup gives when the model names no count.
pub(super) const LARGEST_BY_DEFAULT: u8 = 5;

pub(super) fn side_word(side: Side) -> &'static str {
    match side {
        Side::Income => "Einnahmen",
        Side::Spending => "Ausgaben",
    }
}

/// What a figure of money is: a side, or what is left of the income after the spending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Figure {
    Side(Side),
    Balance,
}

impl Figure {
    pub(super) fn word(self) -> &'static str {
        match self {
            Figure::Side(side) => side_word(side),
            Figure::Balance => "Saldo",
        }
    }
}

/// A figure as a line writes it, never with a minus, so a model never takes it for the other side: a side whose
/// refunds or reversals outweigh it, and a balance spent beyond what came in, are said in words.
pub(super) fn figure_in_words(found: &mut LookedUp, figure: Figure, cents: i64) -> String {
    if cents >= 0 {
        return found.noted(cents);
    }
    let amount = found.noted_below_nought(cents);
    match figure {
        Figure::Side(Side::Spending) => format!("Erstattungen überwiegen um {amount}"),
        Figure::Side(Side::Income) => format!("Rückbuchungen überwiegen um {amount}"),
        Figure::Balance => format!("{amount} mehr ausgegeben als eingenommen"),
    }
}

/// The figure with its word: "Ausgaben 64,12 €", "Ausgaben: Erstattungen überwiegen um 25,00 €".
pub(super) fn side_in_words(found: &mut LookedUp, figure: Figure, cents: i64) -> String {
    let said = figure_in_words(found, figure, cents);
    if cents >= 0 {
        format!("{} {said}", figure.word())
    } else {
        format!("{}: {said}", figure.word())
    }
}

/// A lookup of income and spending with their three figures noted.
fn in_and_out(span: Span, income: Sum, spending: Sum) -> LookedUp {
    let mut found = LookedUp::default();
    let earned = side_in_words(&mut found, Figure::Side(Side::Income), income.cents);
    let spent = side_in_words(&mut found, Figure::Side(Side::Spending), spending.cents);
    let left = side_in_words(&mut found, Figure::Balance, income.cents - spending.cents);
    let into = found.counted_as(income.count, "Buchung", "Buchungen");
    let out = found.counted_as(spending.count, "Buchung", "Buchungen");
    found.line(format!(
        "{}: {earned} ({into}), {spent} ({out}), {left}",
        span.label(),
    ));
    found
}

pub(super) fn income_and_spending(conn: &Connection, span: Span) -> rusqlite::Result<LookedUp> {
    let totals = span.totals(conn)?;
    let (income, spending) = (totals.total(Side::Income), totals.total(Side::Spending));
    if income.count + spending.count == 0 {
        return none_within(conn, Some(span), format!("{}: keine Buchung", span.label()));
    }
    let mut found = in_and_out(span, income, spending);
    if !span.is_one_month() {
        let spending = largest_first(&totals.categories, Side::Spending);
        for part in spending.iter().take(MAX_CATEGORIES_OF_A_YEAR) {
            let cents = figure_in_words(&mut found, Figure::Side(part.side), part.sum.cents);
            found.line(format!("Ausgaben {}: {cents}", name_of(part)));
        }
        found.count_list(spending.len(), MAX_CATEGORIES_OF_A_YEAR);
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

pub(super) fn name_of(part: &Part) -> String {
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

pub(super) fn category(conn: &Connection, step: &Step, span: Span) -> rusqlite::Result<LookedUp> {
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
    if parties.is_empty() {
        let choices = choosing::of_parts(&matching, Thing::Category, span);
        found.asking_back =
            choosing::asked_back(step.query.as_deref(), Among::Categories, &choices);
    }
    if !found.empty && !parties.is_empty() {
        found.line(format!(
            "Auch Partner heißen so: {}. Kann einer gemeint sein, schlage ihn mit partei nach und nenne beide.",
            parties.join(", ")
        ));
    }
    if found.empty {
        let known = category_names(conn)?;
        let named: Vec<&str> = known
            .iter()
            .map(String::as_str)
            .filter(|name| names::named(name, &wanted))
            .collect();
        if !named.is_empty() {
            return without_a_booking(conn, span, &named);
        }
        found.line(format!(
            "Keine passende Kategorie. Bekannte Kategorien: {}",
            known.join(", ")
        ));
    }
    Ok(found)
}

/// A category or a party the archive knows that has no booking in the span: a fact within the days the archive holds.
fn without_a_booking(conn: &Connection, span: Span, named: &[&str]) -> rusqlite::Result<LookedUp> {
    none_within(
        conn,
        Some(span),
        format!("{} {}: keine Buchung", span.label(), named.join(", ")),
    )
}

/// The names the owner sees and the lookup matches, not the keys of the rules.
fn category_names(conn: &Connection) -> rusqlite::Result<Vec<String>> {
    conn.prepare("SELECT name FROM categories ORDER BY direction, position, id")?
        .query_map([], |row| row.get(0))?
        .collect()
}

pub(super) fn known_categories(conn: &Connection) -> rusqlite::Result<String> {
    Ok(format!(
        "Bekannte Kategorien: {}",
        category_names(conn)?.join(", ")
    ))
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

pub(super) fn party(conn: &Connection, step: &Step, span: Span) -> rusqlite::Result<LookedUp> {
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
    if !a_category_holds(&totals, &wanted) {
        let choices = choosing::of_parts(&matching, Thing::Party, span);
        let choices = choosing::with_their_categories(conn, choices)?;
        found.asking_back = choosing::asked_back(step.query.as_deref(), Among::Parties, &choices);
    }
    if found.empty {
        let known = party_names(conn, &spellings, &wanted)?;
        if !known.is_empty() {
            let named: Vec<&str> = known.iter().map(String::as_str).collect();
            return without_a_booking(conn, span, &named);
        }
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

/// Whether a category of the span holds the words too: then a question back of its parties would hide it, and the
/// parties are all named, as a category names the parties of its words.
fn a_category_holds(totals: &Totals, wanted: &[String]) -> bool {
    totals.categories.iter().any(|part| {
        part.name
            .as_deref()
            .is_some_and(|name| names::named(name, wanted))
    })
}

/// The other lookup of a category or a party, where no thing of the kind asked bears the words of `query` in the
/// archive and a thing of the other kind does: a party for words no category bears, a category for words no party
/// bears. The model may take one kind for the other. A thing of the kind asked without a booking in the span is that
/// thing, and its lookup said so.
pub(in crate::chat) fn the_other_kind(
    conn: &Connection,
    tool: Tool,
    query: &str,
) -> rusqlite::Result<Option<Tool>> {
    let wanted = words(Some(query));
    let a_party = !party_names(conn, &Spellings::of(conn)?, &wanted)?.is_empty();
    let a_category = category_names(conn)?
        .iter()
        .any(|name| names::named(name, &wanted));
    Ok(match tool {
        Tool::Category if !a_category && a_party => Some(Tool::Party),
        Tool::Party if !a_party && a_category => Some(Tool::Category),
        _ => None,
    })
}

/// The parties of the archive the words name, in a name or a spelling.
fn party_names(
    conn: &Connection,
    spellings: &Spellings,
    wanted: &[String],
) -> rusqlite::Result<Vec<String>> {
    let parties: Vec<(i64, String)> = conn
        .prepare("SELECT id, name FROM parties ORDER BY name, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(parties
        .into_iter()
        .filter(|(id, name)| spellings.names(*id, name, wanted))
        .map(|(_, name)| name)
        .collect())
}

/// The categories or the parties found, each with its sum and its share of its side in the span.
fn parts_found(span: Span, totals: &Totals, matching: &[&Part]) -> LookedUp {
    let mut found = LookedUp {
        empty: matching.is_empty(),
        ..LookedUp::default()
    };
    for part in matching {
        let side = side_word(part.side);
        let cents = figure_in_words(&mut found, Figure::Side(part.side), part.sum.cents);
        let count = found.counted_as(part.sum.count, "Buchung", "Buchungen");
        let mut line = format!(
            "{} {side} {}: {cents} in {count}",
            span.label(),
            name_of(part),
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
pub(super) fn direction_of(side: Side) -> BookingDirection {
    match side {
        Side::Income => BookingDirection::In,
        Side::Spending => BookingDirection::Out,
    }
}

/// The largest spending or income of a span: its bookings, its parties or its categories, as many as asked.
pub(super) fn largest(conn: &Connection, step: &Step, span: Span) -> rusqlite::Result<LookedUp> {
    let count = usize::from(step.count.unwrap_or(LARGEST_BY_DEFAULT));
    let side = step.direction.unwrap_or(Side::Spending);
    match step.what.as_deref() {
        Some("parteien") => Ok(largest_parts(
            span,
            &span.totals(conn)?.parties,
            (count, side),
            "Partner",
        )),
        Some("kategorien") => Ok(largest_parts(
            span,
            &span.totals(conn)?.categories,
            (count, side),
            "Kategorien",
        )),
        _ => largest_bookings(conn, span, count, side),
    }
}

/// The largest parts of a side, `wanted` being how many and of which side.
fn largest_parts(span: Span, parts: &[Part], wanted: (usize, Side), of: &str) -> LookedUp {
    let (count, side) = wanted;
    let largest = largest_first(parts, side);
    let whole: i64 = largest.iter().map(|part| part.sum.cents).sum();
    let mut found = LookedUp {
        empty: largest.is_empty(),
        ..LookedUp::default()
    };
    found.line(format!(
        "Die größten {} {} nach {of}:",
        side_word(side),
        span.label()
    ));
    for (at, part) in largest.iter().take(count).enumerate() {
        let cents = figure_in_words(&mut found, Figure::Side(side), part.sum.cents);
        let share = percent(part.sum.cents, whole).unwrap_or_default();
        found.line(format!("{}. {}: {cents}, {share}", at + 1, name_of(part)));
    }
    found.count_list(largest.len(), count);
    found.keep_rows(
        largest
            .iter()
            .take(count)
            .map(|part| amount_row(name_of(part), part.sum.cents)),
        largest.len(),
    );
    found
}

fn largest_bookings(
    conn: &Connection,
    span: Span,
    count: usize,
    side: Side,
) -> rusqlite::Result<LookedUp> {
    let (from, to) = span.days();
    let filter = Filter {
        from: Some(from),
        to: Some(to),
        direction: Some(direction_of(side)),
        ..Filter::default()
    };
    let mut largest: Vec<page::Listed> = page::listed(conn, &filter, u32::MAX, 0)?
        .into_iter()
        .filter(|booking| match side {
            Side::Spending => booking.cents < 0,
            Side::Income => booking.cents > 0,
        })
        .collect();
    largest.sort_by_key(|booking| (std::cmp::Reverse(booking.cents.abs()), booking.id));
    let mut found = LookedUp {
        empty: largest.is_empty(),
        ..LookedUp::default()
    };
    found.line(format!(
        "Die größten {} {} nach Buchungen:",
        side_word(side),
        span.label()
    ));
    for (at, booking) in largest.iter().take(count).enumerate() {
        let amount = found.noted(booking.cents);
        let who = booking
            .party
            .clone()
            .or_else(|| booking.other_side.clone())
            .unwrap_or_default();
        found.line(format!("{}. {} {who}: {amount}", at + 1, booking.day));
        found.sources.push(Source::Booking(booking.id));
    }
    found.count_list(largest.len(), count);
    largest.truncate(count);
    found.keep_bookings(conn, &largest, ids_of(&largest))?;
    Ok(found)
}
