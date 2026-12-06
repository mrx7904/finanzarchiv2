//! Parties that are one though their spellings do not fold alike: a name and its longer form, a
//! person with and without a middle name.

use std::collections::{BTreeMap, HashSet};
use std::ops::RangeInclusive;

use jiff::Timestamp;
use rusqlite::{Connection, params};

pub use super::chains::name_chains;

const WORDS_OF_A_PERSONS_NAME: RangeInclusive<usize> = 2..=4;
const MIN_LETTERS_OF_A_PERSONS_WORD: usize = 2;
const MIN_LETTERS_OF_A_FIRST_WORD: usize = 3;
/// A card prints a long name cut and joined: one word this long may be the start of several.
const MIN_LETTERS_CUT_AND_JOINED: usize = 8;

/// Merges the parties whose names are alike (`alike`) once at each start, after the payees: into
/// the one with the owner's category, else the one with the most bookings, each merge a correction
/// "Rückgängig" takes back. Never a party the owner parted or a pair whose merge the owner took
/// back, never parties of two categories, of two categories by rule, or a payment service with a
/// shop. The merged party keeps the group's category, and a longer form of one name takes the
/// shortest, a store's name without card word and store number, unless the owner named it. Returns
/// how many were merged.
pub fn merge_alike(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let apart = kept_apart(conn)?;
    let parties = candidates(conn, &apart.parted)?;
    let mut merged = 0;
    for members in groups_of_alike(&parties, &apart.pairs)
        .values()
        .filter(|members| members.len() > 1)
    {
        let members: Vec<&Party> = members.iter().map(|at| &parties[*at]).collect();
        let Some(category) = the_one_category(&members) else {
            continue;
        };
        let into = weightiest(&members);
        for party in members.iter().filter(|party| party.id != into.id) {
            super::merge(conn, party.id, into.id, now)?;
            merged += 1;
        }
        if into.category.is_none()
            && let Some(category) = category
        {
            conn.execute(
                "UPDATE parties SET category_id = ?2, category_by = 'model' WHERE id = ?1 AND category_id IS NULL
                 AND (category_by IS NULL OR category_by <> 'owner')",
                params![into.id, category],
            )?;
        }
        name_by_the_shortest(conn, &members, into)?;
    }
    Ok(merged)
}

/// A party as `merge_alike` weighs it.
struct Party {
    id: i64,
    name: String,
    words: Vec<String>,
    category: Option<i64>,
    category_by_owner: bool,
    bookings: i64,
    /// The verdict of `categorize::by_rule` on its name.
    rule: Option<Option<i64>>,
    is_payment_service: bool,
}

/// What the owner keeps apart.
struct Apart {
    /// The parties a "Trennen" made or took from.
    parted: HashSet<i64>,
    /// The pairs whose merge the owner took back, both ways.
    pairs: HashSet<(i64, i64)>,
}

fn kept_apart(conn: &Connection) -> rusqlite::Result<Apart> {
    let mut apart = Apart {
        parted: HashSet::new(),
        pairs: HashSet::new(),
    };
    let rows: Vec<(String, Option<String>)> = conn
        .prepare(
            "SELECT kind, detail FROM corrections
             WHERE (kind = 'split' AND undone_at IS NULL) OR (kind = 'merge' AND undone_at IS NOT NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (kind, detail) in rows {
        // A detail that cannot be read, or names one party only, keeps nothing apart.
        let Some(detail) =
            detail.and_then(|detail| serde_json::from_str::<serde_json::Value>(&detail).ok())
        else {
            continue;
        };
        let (Some(from), Some(into)) = (detail["from"].as_i64(), detail["into"].as_i64()) else {
            continue;
        };
        if kind == "split" {
            apart.parted.extend([from, into]);
        } else {
            apart.pairs.extend([(from, into), (into, from)]);
        }
    }
    Ok(apart)
}

/// The parties that hold a booking or a document, without those the owner parted and the two
/// parties that are no one's name.
fn candidates(conn: &Connection, parted: &HashSet<i64>) -> rusqlite::Result<Vec<Party>> {
    let categories = crate::categorize::categories(conn)?;
    let parties: Vec<Party> = conn
        .prepare(
            "SELECT p.id, p.name, p.category_id, coalesce(p.category_by = 'owner', 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id)
             FROM parties p
             WHERE EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id)
                OR EXISTS (SELECT 1 FROM documents d WHERE d.party_id = p.id)
             ORDER BY p.id",
        )?
        .query_map([], |row| {
            let name: String = row.get(1)?;
            Ok(Party {
                id: row.get(0)?,
                words: words_of(&name),
                rule: crate::categorize::by_rule(&name, false, &categories),
                is_payment_service: crate::categorize::payment_service(&name),
                name,
                category: row.get(2)?,
                category_by_owner: row.get(3)?,
                bookings: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(parties
        .into_iter()
        .filter(|party| {
            !parted.contains(&party.id)
                && party.name != super::CARD_SETTLEMENT
                && party.name != super::BANK_FEE
        })
        .collect())
}

/// Whether two parties may stand in one group: not kept apart, both or neither a payment service,
/// no two rules.
fn may_join(one: &Party, other: &Party, apart: &HashSet<(i64, i64)>) -> bool {
    !apart.contains(&(one.id, other.id))
        && one.is_payment_service == other.is_payment_service
        && !matches!((one.rule, other.rule), (Some(a), Some(b)) if a != b)
}

/// The places in `parties` of each group, made by joining pairs that are alike as long as every
/// two members of the joined group may stand together: joined pair by pair alone, a third alike
/// both would bring together what the owner keeps apart.
fn groups_of_alike(parties: &[Party], apart: &HashSet<(i64, i64)>) -> BTreeMap<usize, Vec<usize>> {
    let mut group_of: Vec<usize> = (0..parties.len()).collect();
    let mut groups: BTreeMap<usize, Vec<usize>> =
        (0..parties.len()).map(|at| (at, vec![at])).collect();
    for a in 0..parties.len() {
        for b in a + 1..parties.len() {
            let (ga, gb) = (group_of[a], group_of[b]);
            if ga == gb || !alike(&parties[a].words, &parties[b].words) {
                continue;
            }
            let (left, right) = (&groups[&ga], &groups[&gb]);
            if !left.iter().all(|x| {
                right
                    .iter()
                    .all(|y| may_join(&parties[*x], &parties[*y], apart))
            }) {
                continue;
            }
            // The group of `b` is there, it was read a line above.
            let moved = groups.remove(&gb).unwrap_or_default();
            for at in &moved {
                group_of[*at] = ga;
            }
            groups.entry(ga).or_default().extend(moved);
        }
    }
    groups
}

/// The category of a group: `None` when its parties have two, else the one they have, if any.
/// The owner's choice counts also when it is none, or the model's category would write over it.
fn the_one_category(members: &[&Party]) -> Option<Option<i64>> {
    let mut chosen: Vec<Option<i64>> = members
        .iter()
        .filter(|party| party.category.is_some() || party.category_by_owner)
        .map(|party| party.category)
        .collect();
    chosen.sort_unstable();
    chosen.dedup();
    match chosen[..] {
        [] => Some(None),
        [one] => Some(one),
        _ => None,
    }
}

/// The party the others go into: the owner's category first, then any category, then the most
/// bookings, then the oldest.
fn weightiest<'a>(members: &[&'a Party]) -> &'a Party {
    members
        .iter()
        .max_by_key(|party| {
            (
                party.category_by_owner,
                party.category.is_some(),
                party.bookings,
                -party.id,
            )
        })
        .unwrap_or(&members[0])
}

/// A longer form of one name takes the shortest, where the app named the party. A person keeps
/// the name it has.
fn name_by_the_shortest(
    conn: &Connection,
    members: &[&Party],
    into: &Party,
) -> rusqlite::Result<()> {
    let shortest = members
        .iter()
        .min_by_key(|party| (party.words.len(), party.name.len()))
        .unwrap_or(&into);
    let all_begin_with_it = members
        .iter()
        .all(|party| party.words.starts_with(&shortest.words));
    if !all_begin_with_it || !named_by_app(conn, into.id, &into.name)? {
        return Ok(());
    }
    let name = crate::categorize::shop_of(&crate::naming::without_legal_form(&without_entities(
        &shortest.name,
    )));
    if !name.is_empty() && name != into.name {
        conn.execute(
            "UPDATE parties SET name = ?2 WHERE id = ?1",
            params![into.id, name],
        )?;
    }
    Ok(())
}

/// Names a party by a spelling in use when its name is none: the first spelling read became
/// the name, and a sender that reads better now ("Beispiel AG +49 40 …" as "Beispiel AG") or a
/// booking's other side names it. The spellings in use are the other sides of its bookings
/// that are spellings of it and the senders of its documents as read now; the most frequent wins.
/// Never a name the owner gave. Once at each start, before the chains and merges name theirs.
/// Returns how many were named.
pub fn name_by_use(conn: &Connection) -> rusqlite::Result<usize> {
    let parties: Vec<(i64, String)> = conn
        .prepare("SELECT id, name FROM parties")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut named = 0;
    for (party, name) in parties {
        let folds: HashSet<String> = conn
            .prepare("SELECT spelling FROM party_aliases WHERE party_id = ?1")?
            .query_map([party], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
            .iter()
            .map(|spelling| super::fold(spelling))
            .collect();
        let mut used: BTreeMap<String, (usize, String)> = BTreeMap::new();
        let sides: Vec<String> = conn
            .prepare(
                "SELECT other_side FROM bookings WHERE party_id = ?1 AND replaced_by IS NULL AND other_side IS NOT NULL",
            )?
            .query_map([party], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let documents: Vec<i64> = conn
            .prepare("SELECT id FROM documents WHERE party_id = ?1")?
            .query_map([party], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut senders = Vec::new();
        for document in documents {
            let chosen = crate::checks::chosen_of(conn, document)?;
            senders.extend(crate::naming::sender_of(&chosen));
        }
        for spelling in sides.into_iter().chain(senders) {
            let folded = super::fold(&spelling);
            if folded.is_empty() || !folds.contains(&folded) {
                continue;
            }
            used.entry(folded)
                .or_insert_with(|| (0, spelling.trim().to_owned()))
                .0 += 1;
        }
        if used.is_empty() || used.contains_key(&super::fold(&name)) {
            continue;
        }
        if !named_by_app(conn, party, &name)? {
            continue;
        }
        let Some((_, spelling)) = used.into_values().max_by_key(|(count, _)| *count) else {
            continue;
        };
        let spelling = crate::naming::without_legal_form(&without_entities(&spelling));
        named += conn.execute(
            "UPDATE parties SET name = ?2 WHERE id = ?1",
            params![party, spelling],
        )?;
    }
    Ok(named)
}

/// Whether a party's name is one of its spellings, so the app named it and may name it again.
pub(super) fn named_by_app(conn: &Connection, party: i64, name: &str) -> rusqlite::Result<bool> {
    // A name the owner gave is the owner's, whatever it folds like. A party that cannot be read
    // is taken as named by the app.
    let by_owner: bool = conn
        .query_row(
            "SELECT name_by_owner FROM parties WHERE id = ?1",
            [party],
            |row| row.get(0),
        )
        .unwrap_or(false);
    if by_owner {
        return Ok(false);
    }
    let folded = super::fold(name);
    let spellings: Vec<String> = conn
        .prepare("SELECT spelling FROM party_aliases WHERE party_id = ?1")?
        .query_map([party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(spellings
        .iter()
        .any(|spelling| super::fold(spelling) == folded))
}

/// Whether two names are one: the shorter does not start with a word of a trade, and is the start
/// of the longer word by word, or one long word the longer begins with when its words are joined,
/// or both are a person (two to four words of letters) with the same first and last name.
fn alike(shorter: &[String], longer: &[String]) -> bool {
    let (shorter, longer) = if shorter.len() <= longer.len() {
        (shorter, longer)
    } else {
        (longer, shorter)
    };
    let Some(first) = shorter.first() else {
        return false;
    };
    if TRADE_WORDS.contains(&first.as_str()) || first.chars().count() < MIN_LETTERS_OF_A_FIRST_WORD
    {
        return false;
    }
    if longer.starts_with(shorter) {
        return true;
    }
    // "BEISPIELGRUPP" is "Beispiel Gruppe Limited".
    if shorter.len() == 1
        && longer.len() >= 2
        && first.chars().count() >= MIN_LETTERS_CUT_AND_JOINED
        && longer.concat().starts_with(first.as_str())
    {
        return true;
    }
    let person = |words: &[String]| {
        WORDS_OF_A_PERSONS_NAME.contains(&words.len())
            && words.iter().all(|word| {
                word.chars().all(char::is_alphabetic)
                    && word.chars().count() >= MIN_LETTERS_OF_A_PERSONS_WORD
            })
    };
    // The words between the first and the last must agree: "Max Mustermann" and "Max Peter Mustermann" are one
    // person, "Autohaus Meyer Hamburg" and "Autohaus Schulz Hamburg" two shops.
    let middle = |words: &[String]| -> Vec<String> {
        words
            .get(1..words.len().saturating_sub(1))
            .unwrap_or(&[])
            .iter()
            .map(|word| plain_vowels(word))
            .collect()
    };
    let (short_middle, long_middle) = (middle(shorter), middle(longer));
    person(shorter)
        && person(longer)
        && plain_vowels(first) == plain_vowels(&longer[0])
        && shorter.last().map(|word| plain_vowels(word))
            == longer.last().map(|word| plain_vowels(word))
        && short_middle.iter().all(|word| long_middle.contains(word))
}

/// The words a name is compared by: without card words and store numbers, without what stands in
/// brackets, without numbers and the words of `EMPTY_WORDS`.
fn words_of(name: &str) -> Vec<String> {
    let name = without_entities(name);
    let mut plain = String::new();
    let mut depth = 0_u32;
    for c in name.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let shop = super::shop_name(&crate::naming::without_legal_form(&plain));
    spelled_out(&shop)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| {
            !word.is_empty()
                && !word.chars().all(|c| c.is_ascii_digit())
                && !EMPTY_WORDS.contains(word)
        })
        .map(str::to_owned)
        .collect()
}

/// Lower case with the umlauts written out, so a bank's spelling without them ("Dueruem") is
/// the word with them.
pub(crate) fn spelled_out(text: &str) -> String {
    text.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}

/// A word with its vowels plain, so "Müster", "Muester" and "Muster" are one.
fn plain_vowels(word: &str) -> String {
    word.replace("ae", "a")
        .replace("oe", "o")
        .replace("ue", "u")
}

/// A spelling with the HTML entities an export left in it written as their sign: "GmbH &amp; Co.",
/// printed by some banks as "GmbH +amp, Co.", is "GmbH & Co.".
pub fn without_entities(spelling: &str) -> String {
    spelling
        .replace("&amp;", "&")
        .replace("+amp;", "&")
        .replace("+amp,", "&")
        .replace("&amp,", "&")
}

/// Words of a name that tell nothing about who it is: legal forms, the country of a branch, the
/// end of a web address.
const EMPTY_WORDS: &[&str] = &[
    "gmbh",
    "ggmbh",
    "mbh",
    "co",
    "kg",
    "kgaa",
    "ag",
    "se",
    "sa",
    "s",
    "a",
    "r",
    "l",
    "sarl",
    "sca",
    "cie",
    "et",
    "ltd",
    "limited",
    "unlimited",
    "company",
    "inc",
    "llc",
    "ab",
    "bv",
    "b",
    "v",
    "nv",
    "n",
    "oy",
    "spa",
    "srl",
    "plc",
    "ohg",
    "eg",
    "ev",
    "e",
    "ug",
    "gbr",
    "deutschland",
    "germany",
    "europe",
    "eu",
    "niederlassung",
    "com",
    "de",
    "net",
    "org",
];

/// Words that begin the names of many different shops: a name that starts with one is not the
/// longer form of another.
const TRADE_WORDS: &[&str] = &[
    "restaurant",
    "ristorante",
    "trattoria",
    "pizzeria",
    "baeckerei",
    "backerei",
    "cafe",
    "bistro",
    "imbiss",
    "bar",
    "wirtshaus",
    "gasthaus",
    "gasthof",
    "hotel",
    "parken",
    "parkhaus",
    "apotheke",
    "praxis",
    "dr",
    "kiosk",
    "tankstelle",
    "markt",
    "shop",
    "store",
    "sp",
    "sq",
    "sumup",
    "zettle",
    "lastschrift",
    "gutschrift",
    "ueberweisung",
    "dauerauftrag",
    "kartenzahlung",
    "stadt",
    "gemeinde",
    "stadtwerke",
    "verein",
    "familie",
    "herr",
    "frau",
];
