//! What the corpus says it holds, against what the archive read of it: per account and month the count and the sum
//! of the bookings, and where the corpus names the categories of its parties, per year and category what the
//! evaluations count. A question whose expected value was reckoned from the truths holds only where both agree.

use std::collections::BTreeMap;
use std::path::Path;

use finanzarchiv2_lib::evaluations::{self, Side};
use rusqlite::Connection;
use serde_json::Value;

/// Per account by its IBAN and month ("2024-03"): how many bookings, and their sum in cents.
pub type Tally = BTreeMap<(String, String), (i64, i64)>;

/// Per year, side (`true` for spending) and category, what the evaluations count, in cents. A booking without a
/// category stands under none.
pub type Counted = BTreeMap<(i32, bool, Option<String>), i64>;

/// One booking as a statement's truth prints it: its account, day ("2024-03-08"), cents and party, and whether it
/// moves money between own accounts.
pub struct Printed {
    pub iban: String,
    pub day: String,
    pub cents: i64,
    pub party: String,
    pub moved: bool,
}

/// Every booking of the truths of the statements in layout A, which the code reads whole. A statement of a layout no
/// reader knows waits and holds none in the archive.
pub fn printed(corpus: &Path) -> Vec<Printed> {
    let Ok(entries) = std::fs::read_dir(corpus.join("kontoauszuege")) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for path in entries.filter_map(Result::ok).map(|entry| entry.path()) {
        let Some(truth) = std::fs::read_to_string(&path)
            .ok()
            .filter(|_| {
                path.extension()
                    .is_some_and(|extension| extension == "json")
            })
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        else {
            continue;
        };
        if truth["layout"] != "A" {
            continue;
        }
        let iban = truth["fields"]["iban"]
            .as_str()
            .unwrap_or_default()
            .replace(' ', "");
        for booking in truth["bookings"].as_array().into_iter().flatten() {
            found.push(Printed {
                iban: iban.clone(),
                day: iso_day(booking["date"].as_str().unwrap_or_default()),
                cents: booking["cents"].as_i64().unwrap_or_default(),
                party: booking["party"].as_str().unwrap_or_default().to_owned(),
                moved: booking["move"].as_bool().unwrap_or(false),
            });
        }
    }
    found
}

/// "08.03.2024" as "2024-03-08".
fn iso_day(printed: &str) -> String {
    let mut parts = printed.split('.');
    let (Some(day), Some(month), Some(year)) = (parts.next(), parts.next(), parts.next()) else {
        return String::new();
    };
    format!("{year}-{month}-{day}")
}

pub fn tally_of_truths(printed: &[Printed]) -> Tally {
    let mut tally = Tally::new();
    for booking in printed {
        let month = booking.day.get(..7).unwrap_or_default().to_owned();
        let counted = tally.entry((booking.iban.clone(), month)).or_default();
        counted.0 += 1;
        counted.1 += booking.cents;
    }
    tally
}

pub fn tally_of_archive(conn: &Connection) -> rusqlite::Result<Tally> {
    let mut statement = conn.prepare(
        "SELECT replace(a.iban, ' ', ''), substr(b.day, 1, 7), count(*), sum(b.amount_cents)
         FROM bookings b JOIN accounts a ON a.id = b.account_id
         WHERE b.replaced_by IS NULL GROUP BY 1, 2",
    )?;
    statement
        .query_map([], |row| {
            Ok((
                (
                    row.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    row.get(1)?,
                ),
                (row.get(2)?, row.get(3)?),
            ))
        })?
        .collect()
}

/// How many accounts' months differ, by count or by sum, between the truths and the archive.
pub fn months_apart(truth: &Tally, read: &Tally) -> usize {
    let mut keys: Vec<&(String, String)> = truth.keys().chain(read.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|key| truth.get(*key) != read.get(*key))
        .count()
}

/// What the evaluations count by the rules of "Wie gezählt wird" in the corpus's README: a move is neither income
/// nor spending, a booking counts on the side of its party's category, and money in with a category of spending is a
/// refund that lowers it.
pub fn counted_of_truths(
    printed: &[Printed],
    categories: &BTreeMap<String, String>,
    directions: &BTreeMap<String, String>,
) -> Counted {
    let mut counted = Counted::new();
    for booking in printed.iter().filter(|booking| !booking.moved) {
        let category = categories.get(&booking.party).cloned();
        let direction = category.as_ref().and_then(|name| directions.get(name));
        let (side, cents) = evaluations::side_of(booking.cents, direction.map(String::as_str));
        let year = booking
            .day
            .get(..4)
            .and_then(|year| year.parse().ok())
            .unwrap_or(0);
        *counted
            .entry((year, side == Side::Spending, category))
            .or_default() += cents;
    }
    counted
}

pub fn counted_of_archive(conn: &Connection) -> rusqlite::Result<Counted> {
    let mut counted = Counted::new();
    for year in evaluations::years(conn)? {
        for part in evaluations::year(conn, year)?.categories {
            if part.sum.count > 0 {
                *counted
                    .entry((year, part.side == Side::Spending, part.name))
                    .or_default() += part.sum.cents;
            }
        }
    }
    Ok(counted)
}

/// How many years, sides and categories differ between the truths and the archive.
pub fn categories_apart(truth: &Counted, read: &Counted) -> usize {
    let mut keys: Vec<_> = truth.keys().chain(read.keys()).collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter(|key| truth.get(*key).copied().unwrap_or(0) != read.get(*key).copied().unwrap_or(0))
        .count()
}
