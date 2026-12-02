//! The quick search (#80): the core answers the typed text with at most [`PER_GROUP`] hits per group, documents,
//! accounts, parties and bookings, so the window loads nothing when it opens and finds every booking and party of the
//! archive. Names fold as the owner types them: case, umlauts and "ß" do not matter ("muller" finds "MÜLLER",
//! "strasse" finds "Straße").

use rusqlite::{Connection, params};

use crate::money::Cents;

/// The hits of one group at most.
pub const PER_GROUP: usize = 20;

/// A text as the quick search compares it: lower case, umlauts without their dots, "ß" as "ss".
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'á' | 'à' | 'â' => out.push('a'),
            'ö' | 'ó' | 'ò' | 'ô' => out.push('o'),
            'ü' | 'ú' | 'ù' | 'û' => out.push('u'),
            'é' | 'è' | 'ê' | 'ë' => out.push('e'),
            'ß' => out.push_str("ss"),
            other => out.push(other),
        }
    }
    out
}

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

/// The fold of [`fold`] as SQL, by SQLite's own `replace` and the case-blind `LIKE`: a function of Rust called per row
/// took 40 ms for 50,000 bookings, more than the search may take in all (#80).
fn folded(column: &str) -> String {
    let mut sql = column.to_owned();
    for (from, to) in [
        ("Ä", "a"),
        ("ä", "a"),
        ("Ö", "o"),
        ("ö", "o"),
        ("Ü", "u"),
        ("ü", "u"),
        ("ß", "ss"),
        ("ẞ", "ss"),
        ("é", "e"),
        ("É", "e"),
        // The same letters as `fold` (#141): "Crème" typed exactly did not find a party named so.
        ("á", "a"),
        ("à", "a"),
        ("â", "a"),
        ("ó", "o"),
        ("ò", "o"),
        ("ô", "o"),
        ("ú", "u"),
        ("ù", "u"),
        ("û", "u"),
        ("è", "e"),
        ("ê", "e"),
        ("ë", "e"),
    ] {
        sql = format!("replace({sql}, '{from}', '{to}')");
    }
    sql
}

fn like(text: &str) -> String {
    let escaped = fold(text.trim())
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

/// Keeps the folded text of every booking that has none yet (#80): its other side and its purpose, which a reading
/// never changes. Run on the writing connection before a search; with every booking filled it finds nothing to do.
pub fn fill(conn: &Connection) -> rusqlite::Result<usize> {
    let unfolded: Vec<(i64, Option<String>, String)> = conn
        .prepare("SELECT id, other_side, purpose FROM bookings WHERE search_text IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    if unfolded.is_empty() {
        return Ok(0);
    }
    let tx = conn.unchecked_transaction()?;
    {
        let mut update = tx.prepare("UPDATE bookings SET search_text = ?2 WHERE id = ?1")?;
        for (id, other, purpose) in &unfolded {
            update.execute(params![
                id,
                fold(&format!("{} {purpose}", other.as_deref().unwrap_or("")))
            ])?;
        }
    }
    tx.commit()?;
    Ok(unfolded.len())
}

/// Everything that fits the text, newest bookings first. Bookings without their folded text are found by party and
/// amount only, so [`fill`] runs first.
pub fn search(conn: &Connection, text: &str) -> rusqlite::Result<Found> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Found::default());
    }
    let pattern = like(text);
    let limit = i64::try_from(PER_GROUP).unwrap_or(20);
    let amount = Cents::parse_de(text.trim_end_matches('€').trim())
        .ok()
        .map(|cents| cents.value().abs());

    let documents = super::documents(conn, text, PER_GROUP)?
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
        .collect::<rusqlite::Result<_>>()?;

    let accounts = conn
        .prepare(&format!(
            "SELECT id, name, iban FROM accounts WHERE {} LIKE ?1 ESCAPE '\\' OR replace(coalesce(iban, ''), ' ', '') LIKE ?2 ESCAPE '\\'
             ORDER BY name LIMIT ?3",
            folded("name")
        ))?
        .query_map(params![pattern, pattern.replace(' ', "").to_uppercase(), limit], |row| {
            Ok(Named {
                id: row.get(0)?,
                name: row.get(1)?,
                detail: row.get(2)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    // A party by its name or any spelling, with how many bookings carry it.
    let parties = conn
        .prepare(&format!(
            "SELECT p.id, p.name, (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL) AS n
             FROM parties p
             WHERE {} LIKE ?1 ESCAPE '\\'
                OR EXISTS (SELECT 1 FROM party_aliases a WHERE a.party_id = p.id AND {} LIKE ?1 ESCAPE '\\')
             ORDER BY n DESC, p.name LIMIT ?2",
            folded("p.name"),
            folded("a.spelling")
        ))?
        .query_map(params![pattern, limit], |row| {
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
        .collect::<rusqlite::Result<_>>()?;

    // Every party that fits, not only the first 20 shown: a booking is found by its party too.
    let party_ids: Vec<i64> = conn
        .prepare(&format!(
            "SELECT p.id FROM parties p
             WHERE {} LIKE ?1 ESCAPE '\\'
                OR EXISTS (SELECT 1 FROM party_aliases a WHERE a.party_id = p.id AND {} LIKE ?1 ESCAPE '\\')",
            folded("p.name"),
            folded("a.spelling")
        ))?
        .query_map([&pattern], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let party_ids = serde_json::to_string(&party_ids).unwrap_or_else(|_| "[]".into());
    let bookings = conn
        .prepare(
            "SELECT b.id, coalesce(p.name, b.other_side, b.purpose), b.day, b.amount_cents
             FROM bookings b LEFT JOIN parties p ON p.id = b.party_id
             WHERE b.replaced_by IS NULL
               AND (b.search_text LIKE ?1 ESCAPE '\\' OR abs(b.amount_cents) = ?2
                    OR b.party_id IN (SELECT value FROM json_each(?4)))
             ORDER BY b.day DESC, b.id DESC LIMIT ?3",
        )?
        .query_map(params![pattern, amount, limit, party_ids], |row| {
            let day: String = row.get(2)?;
            let cents: i64 = row.get(3)?;
            let day = day
                .parse::<jiff::civil::Date>()
                .map_or(day.clone(), |day| day.strftime("%d.%m.%Y").to_string());
            let sign = if cents > 0 { "+" } else { "" };
            Ok(Named {
                id: row.get(0)?,
                name: row.get(1)?,
                detail: Some(format!("{day} · {sign}{}", Cents::new(cents))),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;

    Ok(Found {
        documents,
        accounts,
        parties,
        bookings,
    })
}

#[cfg(test)]
mod tests;
