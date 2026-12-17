//! The lookup "Auswahl": what the things the owner picked in a question back hold in its months, each apart and, for
//! several, together, every booking counted once. Code runs it over their ids before the model answers a reply, so the
//! model never has to find them again by words; it is never a tool of the model (knowledge/decision-chat.md, "Asking
//! back").

use std::collections::BTreeSet;

use rusqlite::Connection;

use super::money::{Figure, side_in_words};
use super::span::Month;
use super::{
    BookingHit, BookingsWanted, LookedUp, Span, amount_row, bookings_found, days_of, papers,
};
use crate::chat::{Choice, Source, Thing};
use crate::evaluations::{Side, Sum, side_of};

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
/// line "Zusammen" in which a booking two of them hold counts once. A choice that is no thing of the archive is passed
/// over. Moves between own accounts are not counted, as the choices were not.
pub(in crate::chat) fn of(conn: &Connection, picked: &[&Choice]) -> rusqlite::Result<LookedUp> {
    let mut found = LookedUp::default();
    let mut together = Sides::default();
    let mut counted: BTreeSet<i64> = BTreeSet::new();
    let mut rows = Vec::new();
    let mut with_bookings = 0;
    for choice in picked {
        let Some(thing) = choice.thing else {
            continue;
        };
        if let Thing::Document(id) = thing {
            found.line(format!("Dokument {}", papers::head_of(conn, id)?));
            papers::values(conn, id, &mut found)?;
            found.sources.push(Source::Document(id));
            continue;
        }
        let hits = bookings_of(conn, thing, span_of(choice))?;
        let mut sides = Sides::default();
        for hit in &hits {
            sides.add(hit);
            if counted.insert(hit.id) {
                together.add(hit);
            }
        }
        with_bookings += usize::from(!hits.is_empty());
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
    found.bookings = counted.into_iter().collect();
    found.none = found.bookings.is_empty() && found.sources.is_empty();
    found.empty = found.none;
    Ok(found)
}

/// The label of a choice, with what tells it apart where it has something.
fn labelled(choice: &Choice) -> String {
    if choice.detail.is_empty() {
        return choice.label.clone();
    }
    format!("{} ({})", choice.label, choice.detail)
}

/// The bookings of a party, a category or an account in the span, or in every year where it is none, without the
/// moves. A category holds a booking by its own category, else its party's.
fn bookings_of(
    conn: &Connection,
    thing: Thing,
    span: Option<Span>,
) -> rusqlite::Result<Vec<BookingHit>> {
    let (first_day, last_day) = days_of(span);
    let wanted = BookingsWanted {
        first_day,
        last_day,
        ..BookingsWanted::default()
    };
    let holds = |hit: &BookingHit| match thing {
        Thing::Party(id) => hit.party_id == Some(id),
        Thing::Category(id) => hit.category == Some(id),
        Thing::Account(id) => hit.account == id,
        Thing::Document(_) => false,
    };
    Ok(bookings_found(conn, &wanted)?
        .into_iter()
        .filter(|hit| !hit.moved && holds(hit))
        .collect())
}

/// The spending and the income of bookings, as "Auswertungen" counts them.
#[derive(Default)]
struct Sides {
    spending: Sum,
    income: Sum,
}

impl Sides {
    fn add(&mut self, hit: &BookingHit) {
        let (side, cents) = side_of(hit.cents, hit.direction.as_deref());
        let sum = match side {
            Side::Spending => &mut self.spending,
            Side::Income => &mut self.income,
        };
        sum.cents += cents;
        sum.count += 1;
    }

    /// The side that holds more money.
    fn larger(&self) -> Sum {
        if self.income.cents.abs() > self.spending.cents.abs() {
            self.income
        } else {
            self.spending
        }
    }

    /// "Ausgaben 240,00 € in 3 Buchungen, Einnahmen 20,00 € in 1 Buchung", a side without a booking left out, its
    /// amounts and counts noted as ones the answer may name. "keine Buchung" where neither has one.
    fn in_words(&self, found: &mut LookedUp) -> String {
        let mut said = Vec::new();
        for (side, sum) in [(Side::Spending, self.spending), (Side::Income, self.income)] {
            if sum.count > 0 {
                let amount = side_in_words(found, Figure::Side(side), sum.cents);
                let count = found.counted_as(sum.count, "Buchung", "Buchungen");
                said.push(format!("{amount} in {count}"));
            }
        }
        if said.is_empty() {
            return "keine Buchung".to_owned();
        }
        said.join(", ")
    }
}
