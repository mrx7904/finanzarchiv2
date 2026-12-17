//! The bookings a search finds: by words in party or purpose, by period, amount, account, category and direction, or
//! by none of them. One function finds them for the lookup "buchungen" and for its "Aufstellung", and the lookup always
//! says how many it found, their sum on each side, and their first and last day (knowledge/decision-chat.md, "The
//! lookups").

use std::collections::HashMap;

use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use super::choosing::{self, Among};
use super::money::{Figure, direction_of, known_categories, name_of, side_in_words};
use super::{LookedUp, Span, Step, contains_all, days_of, names, none_within, words};
use crate::bookings::filter::{CONDITION, JOINED, values};
use crate::bookings::{Filter, MOVED, page};
use crate::chat::calls::AskedBack;
use crate::chat::{Choice, Source, Thing};
use crate::directions::BookingDirection;
use crate::evaluations::{Side, side_of};
use crate::money::Cents;

/// How many bookings the lookup lists when the model names no count.
const LISTED_BY_DEFAULT: u8 = 10;

/// What a search of bookings asked, with the accounts and categories its words named, so its "Aufstellung" finds the
/// same bookings whenever it is opened.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookingsWanted {
    #[serde(default)]
    pub query: Option<String>,
    /// ISO days, both included.
    pub first_day: String,
    pub last_day: String,
    /// Bounds of the amount without its sign, both included.
    #[serde(default)]
    pub min_cents: Option<i64>,
    #[serde(default)]
    pub max_cents: Option<i64>,
    /// Any of these, none for every account.
    #[serde(default)]
    pub accounts: Vec<i64>,
    /// Any of these, by the category a booking counts in: its own, else its party's.
    #[serde(default)]
    pub categories: Vec<i64>,
    #[serde(default)]
    pub direction: Option<BookingDirection>,
}

impl BookingsWanted {
    /// The bookings of the words of a query in a span, or in every year where it is none.
    pub(in crate::chat) fn of_words(query: &str, span: Option<Span>) -> Self {
        let (first_day, last_day) = days_of(span);
        Self {
            query: Some(query.to_owned()),
            first_day,
            last_day,
            ..Self::default()
        }
    }

    fn has_words(&self) -> bool {
        !words(self.query.as_deref()).is_empty()
    }

    /// Whether it asks for nothing but words and a period.
    fn only_words(&self) -> bool {
        self.has_words()
            && self.min_cents.is_none()
            && self.max_cents.is_none()
            && self.accounts.is_empty()
            && self.categories.is_empty()
            && self.direction.is_none()
    }

    fn takes(&self, hit: &BookingHit, purpose: &str, wanted: &[String]) -> bool {
        let size = hit.cents.abs();
        (wanted.is_empty() || contains_all(&format!("{} {purpose}", hit.party), wanted))
            && self.min_cents.is_none_or(|min| size >= min)
            && self.max_cents.is_none_or(|max| size <= max)
            && (self.accounts.is_empty() || self.accounts.contains(&hit.account))
            && (self.categories.is_empty()
                || hit
                    .category
                    .is_some_and(|category| self.categories.contains(&category)))
    }

    /// What it asks besides its period and its direction, in words: "mit „Miete“", "ab 500,00 €", "bis 800,00 €",
    /// "Konto Girokonto", "Kategorie Lebensmittel".
    pub(in crate::chat) fn in_words(&self, conn: &Connection) -> rusqlite::Result<Vec<String>> {
        let mut parts = Vec::new();
        if self.has_words() {
            parts.push(format!(
                "mit „{}“",
                self.query.as_deref().unwrap_or("").trim()
            ));
        }
        if let Some(min) = self.min_cents {
            parts.push(format!("ab {}", Cents::new(min)));
        }
        if let Some(max) = self.max_cents {
            parts.push(format!("bis {}", Cents::new(max)));
        }
        if !self.accounts.is_empty() {
            parts.push(format!(
                "Konto {}",
                names_of(conn, ACCOUNTS, &self.accounts)?
            ));
        }
        if !self.categories.is_empty() {
            let named = names_of(conn, CATEGORIES, &self.categories)?;
            parts.push(format!("Kategorie {named}"));
        }
        Ok(parts)
    }

    /// The title of its "Aufstellung": its side, else "Buchungen", and what it asks in words.
    pub(in crate::chat) fn title(&self, conn: &Connection) -> rusqlite::Result<String> {
        let side = match self.direction {
            Some(BookingDirection::In) => "Einnahmen",
            Some(BookingDirection::Out) => "Ausgaben",
            Some(BookingDirection::Moves) | None => "Buchungen",
        };
        Ok(std::iter::once(side.to_owned())
            .chain(self.in_words(conn)?)
            .collect::<Vec<_>>()
            .join(" "))
    }
}

/// A booking a search found.
pub struct BookingHit {
    pub id: i64,
    pub day: String,
    pub cents: i64,
    pub party: String,
    pub party_id: Option<i64>,
    pub account: i64,
    /// The category it counts in, its own else its party's, and that category's direction, "in" or "out".
    pub category: Option<i64>,
    pub direction: Option<String>,
    /// A half of a move between own accounts.
    pub moved: bool,
}

impl BookingHit {
    /// The side it counts on and what it adds there, as "Auswertungen" counts it.
    fn side(&self) -> (Side, i64) {
        side_of(self.cents, self.direction.as_deref())
    }
}

/// The bookings asked, newest first. The period and the direction are those of the filter of "Umsätze", the rest is
/// read here.
pub fn bookings_found(
    conn: &Connection,
    wanted: &BookingsWanted,
) -> rusqlite::Result<Vec<BookingHit>> {
    let filter = Filter {
        from: Some(wanted.first_day.clone()),
        to: Some(wanted.last_day.clone()),
        direction: wanted.direction,
        ..Filter::default()
    };
    let mut statement = conn.prepare(&format!(
        "SELECT b.id, b.day, b.amount_cents, coalesce(p.name, b.other_side, ''), b.purpose, {MOVED}, b.party_id,
                b.account_id, iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)), c.direction
             {JOINED} WHERE {CONDITION} ORDER BY b.day DESC, b.id DESC"
    ))?;
    let mut rows = statement.query(rusqlite::params_from_iter(values(&filter)))?;
    let searched = words(wanted.query.as_deref());
    let mut hits = Vec::new();
    while let Some(row) = rows.next()? {
        let hit = BookingHit {
            id: row.get(0)?,
            day: row.get(1)?,
            cents: row.get(2)?,
            party: row.get(3)?,
            moved: row.get(5)?,
            party_id: row.get(6)?,
            account: row.get(7)?,
            category: row.get(8)?,
            direction: row.get(9)?,
        };
        let purpose: String = row.get(4)?;
        if wanted.takes(&hit, &purpose, &searched) {
            hits.push(hit);
        }
    }
    Ok(hits)
}

/// The lookup "buchungen": what the step asks, in its span or in every year where it is none.
pub(super) fn bookings(
    conn: &Connection,
    step: &Step,
    span: Option<Span>,
) -> rusqlite::Result<LookedUp> {
    let wanted = match wanted_of(conn, step, span)? {
        Ok(wanted) => wanted,
        Err(reason) => {
            return Ok(LookedUp {
                lines: vec![reason],
                ..LookedUp::nothing()
            });
        }
    };
    let hits = bookings_found(conn, &wanted)?;
    let asked = asked_in_words(conn, &wanted, span)?;
    if hits.is_empty() {
        return none_found(conn, &wanted, span, &asked);
    }
    let mut found = LookedUp::default();
    for bound in [wanted.min_cents, wanted.max_cents].into_iter().flatten() {
        found.noted(bound);
    }
    headline(&mut found, &hits, &asked);
    let listed = usize::from(step.count.unwrap_or(LISTED_BY_DEFAULT));
    for hit in hits.iter().take(listed) {
        let amount = found.noted(hit.cents);
        let day = crate::days::german_or_stored(&hit.day);
        let moved = if hit.moved { " (Umbuchung)" } else { "" };
        found.line(format!("{day} {}: {amount}{moved}", hit.party));
        found.sources.push(Source::Booking(hit.id));
    }
    found.count_list(hits.len(), listed);
    if wanted.only_words() {
        others_of_the_one_party(conn, span, &hits, &mut found)?;
    }
    if wanted.accounts.len() > 1 {
        let searched = Searched {
            wanted: &wanted,
            hits: &hits,
            span,
        };
        found.asking_back = accounts_asked_back(conn, step, &searched)?;
    }
    keep_found(conn, &hits, &mut found)?;
    let mut over = Span::asked_over_bookings(
        span,
        super::Tool::Bookings.code(),
        step.query.as_deref().unwrap_or_default(),
    );
    over.wanted = Some(wanted);
    found.over_bookings.push(over);
    Ok(found)
}

/// A search of bookings with what it found, over the months it read, none for every year.
struct Searched<'a> {
    wanted: &'a BookingsWanted,
    hits: &'a [BookingHit],
    span: Option<Span>,
}

/// The question back where the words of an account name several whose bookings lie clearly apart, each told apart by
/// its IBAN and summed over the bookings the search found.
fn accounts_asked_back(
    conn: &Connection,
    step: &Step,
    searched: &Searched<'_>,
) -> rusqlite::Result<Option<AskedBack>> {
    let accounts: HashMap<i64, (String, String)> = conn
        .prepare(ACCOUNTS)?
        .query_map([], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    let choices: Vec<Choice> =
        choosing::sides_by(searched.hits, |hit| Some(hit.account), Thing::Account)
            .into_iter()
            .map(|(id, sides)| {
                let (name, iban) = accounts.get(&id).cloned().unwrap_or_default();
                Choice {
                    detail: iban,
                    within: Some(searched.wanted.clone()),
                    ..choosing::choice_of(Thing::Account(id), name, sides, searched.span)
                }
            })
            .collect();
    Ok(choosing::asked_back(
        step.account.as_deref(),
        Among::Accounts,
        &choices,
    ))
}

/// The search as the step asks it, its words of an account and of categories found in the archive, or why it cannot
/// run.
fn wanted_of(
    conn: &Connection,
    step: &Step,
    span: Option<Span>,
) -> rusqlite::Result<Result<BookingsWanted, String>> {
    let accounts = named_ids(conn, ACCOUNTS, step.account.as_deref())?;
    if accounts.missed {
        return Ok(Err(format!(
            "Kein passendes Konto. Konten: {}",
            accounts.known.join(", ")
        )));
    }
    let categories = named_ids(conn, CATEGORIES, step.category.as_deref())?;
    if categories.missed {
        return Ok(Err(format!(
            "Keine passende Kategorie. Bekannte Kategorien: {}",
            categories.known.join(", ")
        )));
    }
    let (first_day, last_day) = days_of(span);
    Ok(Ok(BookingsWanted {
        query: step.query.clone(),
        first_day,
        last_day,
        min_cents: step.min_cents,
        max_cents: step.max_cents,
        accounts: accounts.ids,
        categories: categories.ids,
        direction: step.direction.map(direction_of),
    }))
}

/// The accounts, each read by its id, its name and its IBAN, which names it too.
const ACCOUNTS: &str = "SELECT id, name, coalesce(iban, '') FROM accounts ORDER BY id";
/// The categories, each read by its id and its name, in the order "Auswertungen" shows them.
const CATEGORIES: &str = "SELECT id, name, '' FROM categories ORDER BY direction, position, id";

/// The ids words named of a table, and every name the table holds for the answer where they named none.
struct NamedIds {
    ids: Vec<i64>,
    known: Vec<String>,
    /// Words were asked and named none.
    missed: bool,
}

/// The rows of `table` whose name or other name holds every word asked, each kept. `table` is one of two fixed
/// queries of this file.
fn named_ids(conn: &Connection, table: &str, asked: Option<&str>) -> rusqlite::Result<NamedIds> {
    let wanted = words(asked);
    let mut found = NamedIds {
        ids: Vec::new(),
        known: Vec::new(),
        missed: false,
    };
    if wanted.is_empty() {
        return Ok(found);
    }
    let mut statement = conn.prepare(table)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let (id, name, other): (i64, String, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
        if names::named(&name, &wanted) || names::named(&other, &wanted) {
            found.ids.push(id);
        }
        found.known.push(name);
    }
    found.missed = found.ids.is_empty();
    Ok(found)
}

/// The names of the rows of `table` with these ids, in its order. `table` is one of two fixed queries of this file.
fn names_of(conn: &Connection, table: &str, ids: &[i64]) -> rusqlite::Result<String> {
    let mut named = Vec::new();
    let mut statement = conn.prepare(table)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        if ids.contains(&row.get(0)?) {
            named.push(row.get::<_, String>(1)?);
        }
    }
    Ok(named.join(", "))
}

/// The search in words for its lines: its period, what else it asks, and its direction.
fn asked_in_words(
    conn: &Connection,
    wanted: &BookingsWanted,
    span: Option<Span>,
) -> rusqlite::Result<String> {
    let period = span.map_or_else(|| "in allen Jahren".to_owned(), Span::label);
    let direction = match wanted.direction {
        Some(BookingDirection::In) => Some("nur Einnahmen".to_owned()),
        Some(BookingDirection::Out) => Some("nur Ausgaben".to_owned()),
        Some(BookingDirection::Moves) | None => None,
    };
    Ok(std::iter::once(period)
        .chain(wanted.in_words(conn)?)
        .chain(direction)
        .collect::<Vec<_>>()
        .join(" "))
}

/// No booking: without words a fact of the archive within the days it holds, with words a search that found nothing.
fn none_found(
    conn: &Connection,
    wanted: &BookingsWanted,
    span: Option<Span>,
    asked: &str,
) -> rusqlite::Result<LookedUp> {
    if wanted.has_words() {
        return Ok(LookedUp {
            lines: vec![format!(
                "Keine Buchung {asked}. {}",
                known_categories(conn)?
            )],
            ..LookedUp::nothing()
        });
    }
    let mut found = none_within(conn, span, format!("Keine Buchung {asked}."))?;
    for bound in [wanted.min_cents, wanted.max_cents].into_iter().flatten() {
        found.noted(bound);
    }
    Ok(found)
}

/// "{n} Buchungen {asked}: Ausgaben X in k Buchungen, Einnahmen Y in j Buchungen, m Umbuchungen nicht mitgezählt,
/// erste am D1, letzte am D2". A side without a booking is left out. Each side is named as a positive sum, as
/// "Auswertungen" names it, and a side its refunds outweigh says so in words.
fn headline(found: &mut LookedUp, hits: &[BookingHit], asked: &str) {
    let mut parts = Vec::new();
    for side in [Side::Spending, Side::Income] {
        let (count, cents) = hits
            .iter()
            .filter(|hit| !hit.moved)
            .map(BookingHit::side)
            .filter(|(of, _)| *of == side)
            .fold((0, 0), |(count, sum), (_, cents)| (count + 1, sum + cents));
        if count > 0 {
            let sum = side_in_words(found, Figure::Side(side), cents);
            let count = found.counted_as(count, "Buchung", "Buchungen");
            parts.push(format!("{sum} in {count}"));
        }
    }
    let moves = hits.iter().filter(|hit| hit.moved).count();
    if moves > 0 {
        let moves = found.counted_as(moves, "Umbuchung", "Umbuchungen");
        parts.push(format!("{moves} zwischen eigenen Konten nicht mitgezählt"));
    }
    // Newest first, so the first booking stands last.
    if let (Some(newest), Some(oldest)) = (hits.first(), hits.last()) {
        parts.push(format!(
            "erste am {}, letzte am {}",
            crate::days::german_or_stored(&oldest.day),
            crate::days::german_or_stored(&newest.day)
        ));
    }
    let all = found.counted_as(hits.len(), "Buchung", "Buchungen");
    found.line(format!("{all} {asked}: {}", parts.join(", ")));
}

/// Keeps for the window the bookings found, the first as "Umsätze" lists them.
fn keep_found(
    conn: &Connection,
    hits: &[BookingHit],
    found: &mut LookedUp,
) -> rusqlite::Result<()> {
    let shown = Filter {
        bookings: Some(
            hits.iter()
                .take(super::ROWS_KEPT)
                .map(|hit| hit.id)
                .collect(),
        ),
        ..Filter::default()
    };
    let listed = page::listed(conn, &shown, u32::MAX, 0)?;
    found.keep_bookings(conn, &listed, hits.iter().map(|hit| hit.id).collect())
}

/// The other bookings of the one party the bookings found belong to, in their period: the words may stand on some
/// bookings of a matter and not on the others. None for bookings of every year or of several parties.
fn others_of_the_one_party(
    conn: &Connection,
    span: Option<Span>,
    hits: &[BookingHit],
    found: &mut LookedUp,
) -> rusqlite::Result<()> {
    let (Some(span), Some(party)) = (span, hits.first().and_then(|hit| hit.party_id)) else {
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
    let totals = span.totals(conn)?;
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
        let others = found.counted_as(others, "Buchung", "Buchungen");
        let (rest, whole) = (
            found.noted(part.sum.cents - of_the_words.abs()),
            found.noted(part.sum.cents),
        );
        found.line(format!(
            "Dazu {others} von {} ohne diese Wörter: {rest}, alle zusammen {whole}",
            name_of(part)
        ));
    }
    Ok(())
}
