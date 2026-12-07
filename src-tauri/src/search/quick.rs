//! The quick search: the core answers the typed text with at most [`MAX_PER_GROUP`] hits per group, documents,
//! accounts, parties and bookings, so the window loads nothing when it opens and finds every booking and party of the
//! archive. Names fold as the owner types them: case, umlauts and "ß" do not matter ("muller" finds "MÜLLER",
//! "strasse" finds "Straße") (knowledge/decision-search.md).

use rusqlite::{Connection, params};

use crate::money::Cents;

pub const MAX_PER_GROUP: usize = 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    pub id: i64,
    pub name: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Found {
    pub documents: Vec<Named>,
    pub accounts: Vec<Named>,
    pub parties: Vec<Named>,
    pub bookings: Vec<Named>,
}

/// Everything that fits the text, newest bookings first. Bookings without their folded text are found by party and
/// amount only, so [`fill`] runs first.
pub fn search(conn: &Connection, text: &str) -> rusqlite::Result<Found> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Found::default());
    }
    let pattern = like_pattern(text);
    Ok(Found {
        documents: documents(conn, text)?,
        accounts: accounts(conn, &pattern)?,
        parties: parties(conn, &pattern)?,
        bookings: bookings(conn, text, &pattern)?,
    })
}

/// Keeps the folded text of every booking that has none yet: its other side and its purpose, which a reading never
/// changes. Run on the writing connection before a search; with every booking filled it finds nothing to do.
pub fn fill(conn: &Connection) -> rusqlite::Result<usize> {
    let unfolded: Vec<Unfolded> = conn
        .prepare("SELECT id, other_side, purpose FROM bookings WHERE search_text IS NULL")?
        .query_map([], |row| {
            Ok(Unfolded {
                booking: row.get(0)?,
                other_side: row.get(1)?,
                purpose: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    if unfolded.is_empty() {
        return Ok(0);
    }
    let tx = conn.unchecked_transaction()?;
    {
        let mut update = tx.prepare("UPDATE bookings SET search_text = ?2 WHERE id = ?1")?;
        for one in &unfolded {
            update.execute(params![
                one.booking,
                fold(&format!(
                    "{} {}",
                    one.other_side.as_deref().unwrap_or(""),
                    one.purpose
                ))
            ])?;
        }
    }
    tx.commit()?;
    Ok(unfolded.len())
}

/// The letters the search folds, as small letters, and what each becomes. Their capitals fold the same.
const FOLDS: [(char, &str); 17] = [
    ('ä', "a"),
    ('á', "a"),
    ('à', "a"),
    ('â', "a"),
    ('ö', "o"),
    ('ó', "o"),
    ('ò', "o"),
    ('ô', "o"),
    ('ü', "u"),
    ('ú', "u"),
    ('ù', "u"),
    ('û', "u"),
    ('é', "e"),
    ('è', "e"),
    ('ê', "e"),
    ('ë', "e"),
    ('ß', "ss"),
];

/// A text as the quick search compares it: lower case, umlauts and accents without their marks, "ß" as "ss".
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match FOLDS.iter().find(|(small, _)| *small == c) {
            Some((_, to)) => out.push_str(to),
            None => out.push(c),
        }
    }
    out
}

struct Unfolded {
    booking: i64,
    other_side: Option<String>,
    purpose: String,
}

/// The fold of [`fold`] as SQL, by SQLite's own `replace` and the case-blind `LIKE`: a function of Rust called per row
/// took 40 ms for 50,000 bookings, more than the search may take in all. `LIKE` folds the case of ASCII alone, so each
/// letter of [`FOLDS`] is replaced in both its cases.
pub(crate) fn folded(column: &str) -> String {
    let mut sql = column.to_owned();
    for (small, to) in FOLDS {
        for letter in std::iter::once(small).chain(capital_of(small)) {
            sql = format!("replace({sql}, '{letter}', '{to}')");
        }
    }
    sql
}

/// The capital of a small letter of [`FOLDS`]. Unicode writes the capital of "ß" as "SS", which `LIKE` finds by "ss"
/// already, and has "ẞ" besides.
fn capital_of(small: char) -> Option<char> {
    if small == 'ß' {
        return Some('ẞ');
    }
    let mut capitals = small.to_uppercase();
    match (capitals.next(), capitals.next()) {
        (Some(capital), None) if capital != small => Some(capital),
        _ => None,
    }
}

/// The folded text as a pattern of `LIKE … ESCAPE '\'`: a typed "%" or "_" is that letter, no wildcard.
pub(crate) fn like_pattern(text: &str) -> String {
    let escaped = fold(text.trim())
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

/// The parties whose name or any spelling fits the pattern `?1`.
fn fitting_parties() -> String {
    format!(
        "{} LIKE ?1 ESCAPE '\\'
                OR EXISTS (SELECT 1 FROM party_aliases a WHERE a.party_id = p.id AND {} LIKE ?1 ESCAPE '\\')",
        folded("p.name"),
        folded("a.spelling")
    )
}

fn max_per_group() -> i64 {
    // A bound too large for its type is no bound.
    i64::try_from(MAX_PER_GROUP).unwrap_or(i64::MAX)
}

fn documents(conn: &Connection, text: &str) -> rusqlite::Result<Vec<Named>> {
    super::documents(conn, text, MAX_PER_GROUP)?
        .into_iter()
        .map(|hit| {
            let name: String = conn.query_row(
                "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
                [hit.document],
                |row| row.get(0),
            )?;
            Ok(Named {
                id: hit.document,
                name,
                detail: hit.line,
            })
        })
        .collect()
}

fn accounts(conn: &Connection, pattern: &str) -> rusqlite::Result<Vec<Named>> {
    conn.prepare(&format!(
        "SELECT id, name, iban FROM accounts WHERE {} LIKE ?1 ESCAPE '\\' OR replace(coalesce(iban, ''), ' ', '') LIKE ?2 ESCAPE '\\'
             ORDER BY name LIMIT ?3",
        folded("name")
    ))?
    .query_map(
        params![pattern, pattern.replace(' ', "").to_uppercase(), max_per_group()],
        |row| {
            Ok(Named {
                id: row.get(0)?,
                name: row.get(1)?,
                detail: row.get(2)?,
            })
        },
    )?
    .collect()
}

fn parties(conn: &Connection, pattern: &str) -> rusqlite::Result<Vec<Named>> {
    conn.prepare(&format!(
        "SELECT p.id, p.name, (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL) AS n
             FROM parties p
             WHERE {}
             ORDER BY n DESC, p.name LIMIT ?2",
        fitting_parties()
    ))?
    .query_map(params![pattern, max_per_group()], |row| {
        let count: i64 = row.get(2)?;
        Ok(Named {
            id: row.get(0)?,
            name: row.get(1)?,
            detail: Some(if count == 1 {
                "1 Buchung".to_owned()
            } else {
                format!("{count} Buchungen")
            }),
        })
    })?
    .collect()
}

/// Every party that fits, not only those of the group shown: a booking is found by its party too.
fn fitting_party_ids(conn: &Connection, pattern: &str) -> rusqlite::Result<String> {
    let ids: Vec<i64> = conn
        .prepare(&format!(
            "SELECT p.id FROM parties p
             WHERE {}",
            fitting_parties()
        ))?
        .query_map([pattern], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // A list of numbers is always written. Were it not, no party would be asked for.
    Ok(serde_json::to_string(&ids).unwrap_or_else(|_| "[]".into()))
}

fn bookings(conn: &Connection, text: &str, pattern: &str) -> rusqlite::Result<Vec<Named>> {
    let amount = super::typed_amount(text).map(|cents| cents.value().abs());
    let party_ids = fitting_party_ids(conn, pattern)?;
    conn.prepare(
        "SELECT b.id, coalesce(p.name, b.other_side, b.purpose), b.day, b.amount_cents
             FROM bookings b LEFT JOIN parties p ON p.id = b.party_id
             WHERE b.replaced_by IS NULL
               AND (b.search_text LIKE ?1 ESCAPE '\\' OR abs(b.amount_cents) = ?2
                    OR b.party_id IN (SELECT value FROM json_each(?4)))
             ORDER BY b.day DESC, b.id DESC LIMIT ?3",
    )?
    .query_map(
        params![pattern, amount, max_per_group(), party_ids],
        |row| {
            let stored_day: String = row.get(2)?;
            let cents: i64 = row.get(3)?;
            // A stored day that is none is shown as it stands.
            let shown_day = stored_day
                .parse::<jiff::civil::Date>()
                .map_or(stored_day.clone(), |day| {
                    day.strftime("%d.%m.%Y").to_string()
                });
            let sign = if cents > 0 { "+" } else { "" };
            Ok(Named {
                id: row.get(0)?,
                name: row.get(1)?,
                detail: Some(format!("{shown_day} · {sign}{}", Cents::new(cents))),
            })
        },
    )?
    .collect()
}

#[cfg(test)]
mod tests;
