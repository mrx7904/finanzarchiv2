//! The question back of the lookups: of the things the words of a question name, those whose answers lie so far apart
//! that a guess between them matters, offered as the choices of a question back the app writes
//! (knowledge/decision-chat.md, "Asking back"). Below the bound the lookup names them all and the chat answers.

use std::collections::HashMap;

use rusqlite::Connection;

use super::money::name_of;
use super::{BookingHit, BookingsWanted, Span, bookings_found, names, words};
use crate::chat::calls::AskedBack;
use crate::chat::{By, Choice, Choosing, Thing};
use crate::evaluations::{Part, Side, Sum, side_of};

/// The smaller of two sums must be at least this share of the larger, in percent.
pub(super) const CLEARLY_SHARE_PERCENT: i64 = 10;
/// The smaller of two sums must be at least this, in cents: 10,00 €.
pub(super) const CLEARLY_CENTS: i64 = 1_000;
/// The most choices a question back of the app holds, the largest. "Andere" names any other.
pub(super) const MAX_CHOICES: usize = 8;

/// Whether two sums are each so large that taking one for the other would give a clearly other answer: the smaller,
/// signs ignored, is at least `CLEARLY_SHARE_PERCENT` of the larger and at least `CLEARLY_CENTS`.
pub(super) fn clearly_other(one: i64, other: i64) -> bool {
    let (one, other) = (one.unsigned_abs(), other.unsigned_abs());
    let (larger, smaller) = (one.max(other), one.min(other));
    smaller >= CLEARLY_CENTS.unsigned_abs()
        && smaller * 100 >= larger * CLEARLY_SHARE_PERCENT.unsigned_abs()
}

/// Whether two sums lie so far apart that a guess between them gives a clearly other value: their difference, signs
/// ignored, is at least `CLEARLY_CENTS` and at least `CLEARLY_SHARE_PERCENT` of the larger.
fn clearly_apart(one: i64, other: i64) -> bool {
    let (one, other) = (one.unsigned_abs(), other.unsigned_abs());
    let difference = one.abs_diff(other);
    difference >= CLEARLY_CENTS.unsigned_abs()
        && difference * 100 >= one.max(other) * CLEARLY_SHARE_PERCENT.unsigned_abs()
}

/// The indices of the sums that are clearly other against the largest, the largest first and equal sums in their
/// order, at most `MAX_CHOICES`. None where fewer than two are, or where no two of them lie clearly apart: things of
/// one word that hold alike, such as monthly invoices of one amount, give the same value whichever is meant, and are
/// all named instead, for every kind of thing alike.
pub(super) fn among(sums: &[i64]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..sums.len()).collect();
    order.sort_by_key(|at| std::cmp::Reverse(sums[*at].unsigned_abs()));
    let Some(largest) = order.first().map(|at| sums[*at]) else {
        return Vec::new();
    };
    let chosen: Vec<usize> = order
        .into_iter()
        .filter(|at| clearly_other(largest, sums[*at]))
        .take(MAX_CHOICES)
        .collect();
    let smallest = chosen.last().map(|at| sums[*at]);
    if chosen.len() < 2 || !smallest.is_some_and(|smallest| clearly_apart(largest, smallest)) {
        return Vec::new();
    }
    chosen
}

/// What the words of a question named that a question back offers, which decides its sentence and whether one or
/// several may be taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Among {
    /// Several parties of one name: one is meant.
    Parties,
    /// Several categories: one or several may be meant.
    Categories,
    /// Several accounts of one name: one is meant.
    Accounts,
    /// Bookings of the words in several categories, where no category or party is named so: one or several may be
    /// meant.
    CategoriesOfBookings,
    /// Bookings of the words of several parties, where no category holds them: one or several may be meant.
    PartiesOfBookings,
    /// Several documents of the words whose amounts lie apart, for a question after one value: one is meant.
    Documents,
}

impl Among {
    fn choosing(self) -> Choosing {
        match self {
            Self::Parties | Self::Accounts | Self::Documents => Choosing::One,
            Self::Categories | Self::CategoriesOfBookings | Self::PartiesOfBookings => {
                Choosing::Several
            }
        }
    }

    /// The sentence that names the words, then the question.
    fn question(self, words: &str) -> String {
        let (sentence, question) = match self {
            Self::Parties => ("passt auf mehrere Partner", "Welchen Partner meinst du?"),
            Self::Categories => (
                "passt auf mehrere Kategorien",
                "Welche Kategorien meinst du?",
            ),
            Self::Accounts => ("passt auf mehrere Konten", "Welches Konto meinst du?"),
            Self::CategoriesOfBookings => (
                "steht in Buchungen mehrerer Kategorien",
                "Welche meinst du?",
            ),
            Self::PartiesOfBookings => ("steht in Buchungen mehrerer Partner", "Welche meinst du?"),
            Self::Documents => ("passt auf mehrere Dokumente", "Welches Dokument meinst du?"),
        };
        format!("„{words}“ {sentence}. {question}")
    }
}

/// The question back of the app over `candidates`, each with its sum: those clearly other against the largest. None
/// where fewer than two are, or no words were asked.
pub(super) fn asked_back(
    query: Option<&str>,
    among: Among,
    candidates: &[Choice],
) -> Option<AskedBack> {
    let asked = query.map(str::trim).filter(|asked| !asked.is_empty())?;
    let sums: Vec<i64> = candidates
        .iter()
        .map(|choice| choice.cents.unwrap_or_default())
        .collect();
    let choices: Vec<Choice> = self::among(&sums)
        .into_iter()
        .map(|at| candidates[at].clone())
        .collect();
    (!choices.is_empty()).then(|| AskedBack {
        question: among.question(asked),
        words: Some(asked.to_owned()),
        choosing: among.choosing(),
        choices,
    })
}

/// A thing of the archive as a choice of the app, with its sum in the span, none for every year.
pub(super) fn choice_of(thing: Thing, label: String, sum: Sum, span: Option<Span>) -> Choice {
    let (first_month, last_month) = span.map(Span::to_asked).unzip();
    Choice {
        label,
        detail: String::new(),
        count: Some(sum.count),
        cents: Some(sum.cents),
        by: By::App,
        thing: Some(thing),
        first_month,
        last_month,
        preselected: false,
    }
}

/// Each thing once, on the side that holds more of its money: a party paid and paying back is one choice.
pub(super) fn each_once(sums: Vec<(i64, Sum)>) -> Vec<(i64, Sum)> {
    let mut once: Vec<(i64, Sum)> = Vec::new();
    for (id, sum) in sums {
        match once.iter_mut().find(|(kept, _)| *kept == id) {
            Some(kept) if kept.1.cents.abs() < sum.cents.abs() => kept.1 = sum,
            Some(_) => {}
            None => once.push((id, sum)),
        }
    }
    once
}

/// The sum of the bookings on each side, keyed by `key`, as "Auswertungen" counts them. Moves and bookings without a
/// key are left out.
pub(super) fn sums_by(
    hits: &[BookingHit],
    key: impl Fn(&BookingHit) -> Option<i64>,
) -> Vec<(i64, Sum)> {
    let mut sums: Vec<((i64, Side), Sum)> = Vec::new();
    for hit in hits.iter().filter(|hit| !hit.moved) {
        let Some(id) = key(hit) else {
            continue;
        };
        let (side, cents) = side_of(hit.cents, hit.direction.as_deref());
        match sums.iter_mut().find(|(kept, _)| *kept == (id, side)) {
            Some((_, sum)) => {
                sum.cents += cents;
                sum.count += 1;
            }
            None => sums.push(((id, side), Sum { cents, count: 1 })),
        }
    }
    each_once(sums.into_iter().map(|((id, _), sum)| (id, sum)).collect())
}

/// One way to group the bookings of a subject: by what, as which thing, with the names of its rows.
struct Grouping {
    among: Among,
    key: fn(&BookingHit) -> Option<i64>,
    thing: fn(i64) -> Thing,
    names: &'static str,
}

/// The categories first: a subject the owner files under categories is asked by them, by its parties only where none
/// of its bookings has a category.
const GROUPINGS: [Grouping; 2] = [
    Grouping {
        among: Among::CategoriesOfBookings,
        key: |hit| hit.category,
        thing: Thing::Category,
        names: "SELECT id, name FROM categories",
    },
    Grouping {
        among: Among::PartiesOfBookings,
        key: |hit| hit.party_id,
        thing: Thing::Party,
        names: "SELECT id, name FROM parties",
    },
];

/// The question back where the words of a category or a party the archive does not have stand in bookings that
/// several categories hold, or, where none of them has a category, several parties: each as a choice with its sum,
/// ticked where its own name holds the words. Bookings one category holds alone, or nearly so, ask nothing back.
pub(in crate::chat) fn spread(
    conn: &Connection,
    query: &str,
    span: Option<Span>,
) -> rusqlite::Result<Option<AskedBack>> {
    let hits = bookings_found(conn, &BookingsWanted::of_words(query, span))?;
    let wanted = words(Some(query));
    for grouping in &GROUPINGS {
        let named = names_by_id(conn, grouping.names)?;
        let candidates: Vec<Choice> = sums_by(&hits, grouping.key)
            .into_iter()
            .map(|(id, sum)| {
                let label = named.get(&id).cloned().unwrap_or_default();
                Choice {
                    preselected: names::named(&label, &wanted),
                    ..choice_of((grouping.thing)(id), label, sum, span)
                }
            })
            .collect();
        if !candidates.is_empty() {
            return Ok(asked_back(Some(query), grouping.among, &candidates));
        }
    }
    Ok(None)
}

/// The names of the rows a query of an id and a name reads, by their id.
fn names_by_id(conn: &Connection, query: &str) -> rusqlite::Result<HashMap<i64, String>> {
    conn.prepare(query)?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect()
}

/// The categories or the parties of a span as choices, each once.
pub(super) fn of_parts(parts: &[&Part], thing: fn(i64) -> Thing, span: Span) -> Vec<Choice> {
    let sums = parts
        .iter()
        .filter_map(|part| part.id.map(|id| (id, part.sum)))
        .collect();
    each_once(sums)
        .into_iter()
        .map(|(id, sum)| {
            let label = parts
                .iter()
                .find(|part| part.id == Some(id))
                .map(|part| name_of(part))
                .unwrap_or_default();
            choice_of(thing(id), label, sum, Some(span))
        })
        .collect()
}

/// The choices of parties, each told apart by its category where it has one: two parties may bear one name.
pub(super) fn with_their_categories(
    conn: &Connection,
    choices: Vec<Choice>,
) -> rusqlite::Result<Vec<Choice>> {
    let categories = names_by_id(
        conn,
        "SELECT p.id, c.name FROM parties p JOIN categories c ON c.id = p.category_id",
    )?;
    Ok(choices
        .into_iter()
        .map(|choice| match choice.thing {
            Some(Thing::Party(id)) => Choice {
                detail: categories.get(&id).cloned().unwrap_or_default(),
                ..choice
            },
            _ => choice,
        })
        .collect())
}
