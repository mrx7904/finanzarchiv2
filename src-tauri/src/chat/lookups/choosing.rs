//! The question back of the lookups: of the things the words of a question name, those whose answers lie so far apart
//! that a guess between them matters, offered as the choices of a question back the app writes
//! (knowledge/decision-chat.md, "Asking back"). Below the bound the lookup names them all and the chat answers.

use std::collections::HashMap;

use rusqlite::Connection;

use super::money::{Figure, name_of, side_in_words};
use super::{BookingHit, BookingsWanted, LookedUp, Span, bookings_found};
use crate::chat::calls::AskedBack;
use crate::chat::{By, Choice, ChoiceSides, Choosing, Thing};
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
/// order, at most `MAX_CHOICES`, for a question back that takes one or several. Where one is taken, a choice is kept
/// only clearly apart from every other kept: of things that hold alike, such as monthly invoices of one amount, the
/// first stands for all, as whichever is meant gives the same value. Where several are taken their sums are added, so
/// each thing stays and the set needs its largest and its smallest clearly apart. None where fewer than two are kept.
pub(super) fn among(sums: &[i64], choosing: Choosing) -> Vec<usize> {
    let mut order: Vec<usize> = (0..sums.len()).collect();
    order.sort_by_key(|at| std::cmp::Reverse(sums[*at].unsigned_abs()));
    let Some(largest) = order.first().map(|at| sums[*at]) else {
        return Vec::new();
    };
    let mut kept: Vec<usize> = Vec::new();
    for at in order {
        let apart = choosing == Choosing::Several
            || kept
                .iter()
                .all(|other| clearly_apart(sums[*other], sums[at]));
        if kept.len() < MAX_CHOICES && clearly_other(largest, sums[at]) && apart {
            kept.push(at);
        }
    }
    let smallest = kept.last().map(|at| sums[*at]);
    if kept.len() < 2 || !smallest.is_some_and(|smallest| clearly_apart(largest, smallest)) {
        return Vec::new();
    }
    kept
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
    let choices: Vec<Choice> = self::among(&sums, among.choosing())
        .into_iter()
        .map(|at| candidates[at].clone())
        .collect();
    (!choices.is_empty()).then(|| AskedBack {
        question: among.question(asked),
        words: Some(asked.to_owned()),
        choosing: among.choosing(),
        choices,
        candidates: candidates.to_vec(),
    })
}

/// A thing of the archive as a choice of the app, with what it holds in the span, none for every year. Its sum is
/// that of the side holding more of its money, its count that of both sides.
pub(super) fn choice_of(thing: Thing, label: String, sides: Sides, span: Option<Span>) -> Choice {
    let (first_month, last_month) = span.map(Span::to_asked).unzip();
    Choice {
        label,
        detail: String::new(),
        count: Some(sides.count()),
        cents: Some(sides.larger().cents),
        sides: Some(sides.of_a_choice()),
        within: None,
        by: By::App,
        thing: Some(thing),
        first_month,
        last_month,
        preselected: false,
    }
}

/// What a thing holds on each side, as "Auswertungen" counts it.
#[derive(Debug, Default, Clone, Copy)]
pub(in crate::chat) struct Sides {
    spending: Sum,
    income: Sum,
}

impl Sides {
    pub(in crate::chat) fn add(&mut self, side: Side, sum: Sum) {
        let kept = match side {
            Side::Spending => &mut self.spending,
            Side::Income => &mut self.income,
        };
        kept.cents += sum.cents;
        kept.count += sum.count;
    }

    pub(in crate::chat) fn add_hit(&mut self, hit: &BookingHit) {
        let (side, cents) = side_of(hit.cents, hit.direction.as_deref());
        self.add(side, Sum { cents, count: 1 });
    }

    pub(in crate::chat) fn plus(mut self, other: Self) -> Self {
        self.add(Side::Spending, other.spending);
        self.add(Side::Income, other.income);
        self
    }

    /// The side that holds more money.
    pub(in crate::chat) fn larger(&self) -> Sum {
        if self.income.cents.abs() > self.spending.cents.abs() {
            self.income
        } else {
            self.spending
        }
    }

    /// How many bookings, or pieces of "Auswertungen", it holds on both sides.
    pub(in crate::chat) fn count(&self) -> u32 {
        self.spending.count + self.income.count
    }

    fn of_a_choice(&self) -> ChoiceSides {
        let held = |sum: Sum| (sum.count > 0).then_some(sum.cents);
        ChoiceSides {
            spending: held(self.spending),
            income: held(self.income),
        }
    }

    /// "Ausgaben 240,00 € in 3 Buchungen, Einnahmen 20,00 € in 1 Buchung", a side without a booking left out, its
    /// amounts and counts noted as ones the answer may name. "keine Buchung" where neither has one.
    pub(in crate::chat) fn in_words(&self, found: &mut LookedUp) -> String {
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

/// Whether a booking found counts for `thing`. An account holds every booking on it, moves between own accounts
/// included: an account filled only by moves, such as a savings account, is told apart from another by them. A party
/// and a category leave the moves out, as "Auswertungen" does.
pub(in crate::chat) fn holds(thing: Thing, hit: &BookingHit) -> bool {
    match thing {
        Thing::Party(id) => !hit.moved && hit.party_id == Some(id),
        Thing::Category(id) => !hit.moved && hit.category == Some(id),
        Thing::Account(id) => hit.account == id,
        Thing::Document(_) => false,
    }
}

/// What the bookings found hold on each side, by the id `key` gives, of the things `thing` makes of it, each once in
/// the order first found. A booking its thing does not hold, and one without a key, is left out.
pub(super) fn sides_by(
    hits: &[BookingHit],
    key: impl Fn(&BookingHit) -> Option<i64>,
    thing: fn(i64) -> Thing,
) -> Vec<(i64, Sides)> {
    let mut by_id: Vec<(i64, Sides)> = Vec::new();
    for hit in hits {
        let Some(id) = key(hit).filter(|id| holds(thing(*id), hit)) else {
            continue;
        };
        match by_id.iter_mut().find(|(kept, _)| *kept == id) {
            Some((_, sides)) => sides.add_hit(hit),
            None => {
                let mut sides = Sides::default();
                sides.add_hit(hit);
                by_id.push((id, sides));
            }
        }
    }
    by_id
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
/// several categories hold, or, where none of them has a category, several parties: each as a choice with its sum
/// over the bookings of the words. Bookings one category holds alone, or nearly so, ask nothing back. No choice is
/// ticked: a category or a party whose own name holds the words is looked up as itself before.
pub(in crate::chat) fn spread(
    conn: &Connection,
    query: &str,
    span: Option<Span>,
) -> rusqlite::Result<Option<AskedBack>> {
    let within = BookingsWanted::of_words(query, span);
    let hits = bookings_found(conn, &within)?;
    for grouping in &GROUPINGS {
        let named = names_by_id(conn, grouping.names)?;
        let candidates: Vec<Choice> = sides_by(&hits, grouping.key, grouping.thing)
            .into_iter()
            .map(|(id, sides)| {
                let label = named.get(&id).cloned().unwrap_or_default();
                Choice {
                    within: Some(within.clone()),
                    ..choice_of((grouping.thing)(id), label, sides, span)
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

/// The categories or the parties of a span as choices, each once with what it holds on both sides, as "Auswertungen"
/// counts it.
pub(super) fn of_parts(parts: &[&Part], thing: fn(i64) -> Thing, span: Span) -> Vec<Choice> {
    let mut by_id: Vec<(i64, String, Sides)> = Vec::new();
    for part in parts {
        let Some(id) = part.id else {
            continue;
        };
        match by_id.iter_mut().find(|(kept, _, _)| *kept == id) {
            Some((_, _, sides)) => sides.add(part.side, part.sum),
            None => {
                let mut sides = Sides::default();
                sides.add(part.side, part.sum);
                by_id.push((id, name_of(part), sides));
            }
        }
    }
    by_id
        .into_iter()
        .map(|(id, label, sides)| choice_of(thing(id), label, sides, Some(span)))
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
