//! A category or a party found loosely: by the fold of the quick search, so case and umlauts do not matter, and a
//! party also by each spelling the archive keeps of it (knowledge/decision-parties.md). A party not found is answered
//! with the names nearest to what was asked.

use std::collections::HashMap;

use rusqlite::Connection;

use super::contains_all;
use crate::search::quick::fold;

/// How many near names a party not found is answered with.
const MAX_NEAR_NAMES: usize = 5;
/// The letters a word of the query and a word of a name must begin alike in to be near.
const MIN_LETTERS_ALIKE: usize = 3;

/// Whether `name` holds every word asked. No word names nothing.
pub(in crate::chat) fn named(name: &str, wanted: &[String]) -> bool {
    !wanted.is_empty() && contains_all(name, wanted)
}

/// The spellings of every party, by its id.
pub(in crate::chat) struct Spellings(HashMap<i64, Vec<String>>);

impl Spellings {
    pub(in crate::chat) fn of(conn: &Connection) -> rusqlite::Result<Self> {
        let mut by_party: HashMap<i64, Vec<String>> = HashMap::new();
        let mut statement = conn.prepare("SELECT party_id, spelling FROM party_aliases")?;
        let mut rows = statement.query([])?;
        while let Some(row) = rows.next()? {
            by_party.entry(row.get(0)?).or_default().push(row.get(1)?);
        }
        Ok(Self(by_party))
    }

    /// Whether the party is named by every word asked, in its name or in one of its spellings.
    pub(in crate::chat) fn names(&self, party: i64, name: &str, wanted: &[String]) -> bool {
        named(name, wanted)
            || self
                .0
                .get(&party)
                .is_some_and(|spellings| spellings.iter().any(|one| named(one, wanted)))
    }
}

/// The names nearest to the words asked: those a word of which begins as a word asked does, the most letters alike
/// first. None where no name is near.
pub(in crate::chat) fn nearest<'a>(
    names: impl Iterator<Item = &'a str>,
    wanted: &[String],
) -> Vec<String> {
    let mut near: Vec<(usize, &str)> = names
        .filter_map(|name| {
            let alike = fold(name)
                .split(|c: char| !c.is_alphanumeric())
                .flat_map(|word| wanted.iter().map(move |asked| letters_alike(word, asked)))
                .max()?;
            (alike >= MIN_LETTERS_ALIKE).then_some((alike, name))
        })
        .collect();
    near.sort_by_key(|(alike, _)| std::cmp::Reverse(*alike));
    near.into_iter()
        .take(MAX_NEAR_NAMES)
        .map(|(_, name)| name.to_owned())
        .collect()
}

/// How many letters two words begin with alike.
fn letters_alike(one: &str, other: &str) -> usize {
    one.chars()
        .zip(other.chars())
        .take_while(|(a, b)| a == b)
        .count()
}
