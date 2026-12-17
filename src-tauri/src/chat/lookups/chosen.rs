//! The lookup "Auswahl": what the things the owner picked in a question back hold, counted over what the card counted
//! them by, each apart and, for several, together. Code runs it over their ids before the model answers a reply, so the
//! model never has to find them again by words; it is never a tool of the model (knowledge/decision-chat.md, "Asking
//! back").

use rusqlite::{Connection, OptionalExtension};

use super::choosing::{self, Sides};
use super::span::Month;
use super::{
    BookingHit, BookingsWanted, LookedUp, ROWS_KEPT, Span, amount_row, bookings_found, days_of,
    papers,
};
use crate::chat::{Choice, Source, Thing};
use crate::evaluations::Part;

/// The months a choice of the app holds, none for every year and for a choice that is no thing of the archive.
pub(in crate::chat) fn span_of(choice: &Choice) -> Option<Span> {
    let first = Month::of_text(choice.first_month.as_deref()?)?;
    let last = Month::of_text(choice.last_month.as_deref()?)?;
    Span::months(first, last)
}

/// The months of a choice in words: "2026", "März bis August 2026", "in allen Jahren".
pub(in crate::chat) fn period_of(choice: &Choice) -> String {
    span_of(choice).map_or_else(|| "in allen Jahren".to_owned(), Span::label)
}

/// What the things picked hold: a line for each, a document with its values, and for several things with bookings a
/// line "Zusammen". The things of one question back never share a booking, as a booking has one party, one category
/// and one account, so together is the sum of each. A choice that is no thing of the archive is passed over, a thing
/// gone from the archive since is said to be.
pub(in crate::chat) fn of(conn: &Connection, picked: &[&Choice]) -> rusqlite::Result<LookedUp> {
    let mut found = LookedUp::default();
    let mut together = Sides::default();
    let mut bookings: Vec<i64> = Vec::new();
    let mut rows = Vec::new();
    let mut with_bookings = 0;
    for choice in picked {
        let Some(thing) = choice.thing else {
            continue;
        };
        if let Thing::Document(id) = thing {
            document(conn, choice, id, &mut found)?;
            continue;
        }
        let Held { sides, ids } = held(conn, choice, thing)?;
        together = together.plus(sides);
        with_bookings += usize::from(!ids.is_empty());
        bookings.extend(ids);
        let label = labelled(choice);
        let said = sides.in_words(&mut found);
        found.line(format!("{label}, {}: {said}", period_of(choice)));
        rows.push(amount_row(label, sides.larger().cents));
    }
    if with_bookings > 1 {
        let said = together.in_words(&mut found);
        found.line(format!("Zusammen: {said}"));
        rows.push(amount_row("Zusammen".to_owned(), together.larger().cents));
    }
    let count = rows.len();
    found.keep_rows(rows, count);
    found.sources.extend(
        bookings
            .iter()
            .take(ROWS_KEPT)
            .map(|id| Source::Booking(*id)),
    );
    found.bookings = bookings;
    found.none = found.bookings.is_empty() && found.sources.is_empty();
    found.empty = found.none;
    Ok(found)
}

/// A document picked, with its values, or a line that it is no longer in the archive.
fn document(
    conn: &Connection,
    choice: &Choice,
    id: i64,
    found: &mut LookedUp,
) -> rusqlite::Result<()> {
    let kept: Option<i64> = conn
        .query_row("SELECT id FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .optional()?;
    if kept.is_none() {
        found.line(format!("{}: nicht mehr im Archiv", labelled(choice)));
        return Ok(());
    }
    found.line(format!("Dokument {}", papers::head_of(conn, id)?));
    papers::values(conn, id, found)?;
    found.sources.push(Source::Document(id));
    Ok(())
}

/// The label of a choice, with what tells it apart where it has something.
fn labelled(choice: &Choice) -> String {
    if choice.detail.is_empty() {
        return choice.label.clone();
    }
    format!("{} ({})", choice.label, choice.detail)
}

/// What a thing picked holds, and its bookings, newest first.
struct Held {
    sides: Sides,
    ids: Vec<i64>,
}

/// What a thing picked holds, counted as its choice was: over the search the choice was summed over where it was,
/// else over its months as "Auswertungen" counts a party or a category, with what is paid back for it and its
/// invoices paid outside.
fn held(conn: &Connection, choice: &Choice, thing: Thing) -> rusqlite::Result<Held> {
    let span = span_of(choice);
    let wanted = choice.within.clone().unwrap_or_else(|| {
        let (first_day, last_day) = days_of(span);
        BookingsWanted {
            first_day,
            last_day,
            ..BookingsWanted::default()
        }
    });
    let hits: Vec<BookingHit> = bookings_found(conn, &wanted)?
        .into_iter()
        .filter(|hit| choosing::holds(thing, hit))
        .collect();
    let ids = hits.iter().map(|hit| hit.id).collect();
    let sides = match (&choice.within, span) {
        (None, Some(span)) if !matches!(thing, Thing::Account(_)) => {
            as_evaluated(conn, thing, span)?
        }
        _ => hits.iter().fold(Sides::default(), |mut sides, hit| {
            sides.add_hit(hit);
            sides
        }),
    };
    Ok(Held { sides, ids })
}

/// What a party or a category holds in a span, as "Auswertungen" counts it.
fn as_evaluated(conn: &Connection, thing: Thing, span: Span) -> rusqlite::Result<Sides> {
    let totals = span.totals(conn)?;
    let (parts, id): (&[Part], i64) = match thing {
        Thing::Party(id) => (&totals.parties, id),
        Thing::Category(id) => (&totals.categories, id),
        Thing::Account(_) | Thing::Document(_) => return Ok(Sides::default()),
    };
    Ok(parts
        .iter()
        .filter(|part| part.id == Some(id))
        .fold(Sides::default(), |mut sides, part| {
            sides.add(part.side, part.sum);
            sides
        }))
}
