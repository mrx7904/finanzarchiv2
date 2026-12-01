//! Parties that are one though their spellings do not fold alike (#117): the stores of a chain,
//! a name and its longer form, a person with and without a middle name.

use std::collections::{BTreeMap, HashSet};

use jiff::Timestamp;
use rusqlite::{Connection, params};

/// A chain whose stores a bank prints with their owner or place: every spelling that starts with
/// one of its words is the chain, unless it starts with one of its other businesses.
pub struct Chain {
    pub key: &'static str,
    pub name: &'static str,
    words: &'static [&'static str],
    except: &'static [&'static str],
}

const fn chain(
    key: &'static str,
    name: &'static str,
    words: &'static [&'static str],
    except: &'static [&'static str],
) -> Chain {
    Chain {
        key,
        name,
        words,
        except,
    }
}

/// The chains, by the words a bank starts their spellings with (lower case, card words and store
/// numbers already left out).
pub const CHAINS: &[Chain] = &[
    chain("rewe", "REWE", &["rewe"], &[]),
    chain("edeka", "EDEKA", &["edeka"], &[]),
    chain("aldi", "ALDI", &["aldi"], &["aldi talk"]),
    chain("lidl", "Lidl", &["lidl"], &["lidl connect"]),
    chain("kaufland", "Kaufland", &["kaufland"], &[]),
    chain(
        "penny",
        "PENNY",
        &["penny markt", "penny-markt", "penny sagt"],
        &[],
    ),
    chain("netto", "Netto", &["netto marken", "netto filiale"], &[]),
    chain(
        "mcdonalds",
        "McDonald's",
        &["mcdonalds", "mcdonald's", "mc donalds", "mcdonald"],
        &[],
    ),
    chain(
        "burgerking",
        "Burger King",
        &["burger king", "burgerking"],
        &[],
    ),
    chain("kfc", "KFC", &["kfc"], &[]),
    chain(
        "dm",
        "dm-drogerie markt",
        &[
            "dm drogerie",
            "dm-drogerie",
            "dm drogeriemarkt",
            "dm-drogeriemarkt",
        ],
        &[],
    ),
    chain("rossmann", "Rossmann", &["rossmann"], &[]),
    chain("cineplex", "Cineplex", &["cineplex"], &[]),
    chain("spotify", "Spotify", &["spotify"], &[]),
    chain("netflix", "Netflix", &["netflix"], &[]),
    chain(
        "amazon",
        "Amazon",
        &[
            "amazon eu",
            "amazon payments",
            "amzn mktp",
            "amazon.de",
            "amazon de ",
        ],
        &[],
    ),
    chain(
        "amazondigital",
        "Amazon Digital",
        &["amazon digital", "amazon media"],
        &[],
    ),
    chain("paypal", "PayPal", &["paypal"], &[]),
    chain(
        "deutschebahn",
        "Deutsche Bahn",
        &["db vertrieb", "db fernverkehr", "db regio", "deutsche bahn"],
        &[],
    ),
    chain(
        "appleservices",
        "Apple Services",
        &[
            "apple services",
            "apple.com bill",
            "apple.com/bill",
            "itunes",
        ],
        &[],
    ),
    chain("hm", "H&M", &["h+m", "h&m"], &[]),
    chain(
        "peekcloppenburg",
        "Peek & Cloppenburg",
        &[
            "p+c",
            "p&c",
            "peek & cloppenburg",
            "peek und cloppenburg",
            "peek&cloppenburg",
        ],
        &[],
    ),
    chain(
        "steam",
        "Steam",
        &[
            "steam games",
            "steampowered",
            "www.steampowered",
            "valve co",
        ],
        &[],
    ),
    chain("aral", "Aral", &["aral"], &[]),
    chain("shell", "Shell", &["shell"], &[]),
    chain("esso", "Esso", &["esso"], &[]),
];

/// The chain of a shop's name (lower case, as `shop_name` gives it).
pub fn chain_of(shop: &str) -> Option<&'static Chain> {
    let starts = |word: &str| {
        shop.strip_prefix(word).is_some_and(|rest| {
            word.ends_with(' ')
                || rest
                    .chars()
                    .next()
                    .is_none_or(|next| !next.is_alphanumeric())
        })
    };
    CHAINS.iter().find(|chain| {
        chain.words.iter().any(|word| starts(word)) && !chain.except.iter().any(|word| starts(word))
    })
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

/// Words that begin the names of many different shops: a name that starts with one is no longer
/// form of another.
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

/// A name lower case with its umlauts written out.
fn spelled_out(text: &str) -> String {
    text.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}

/// The words a name is compared by: without card words and store numbers, without what stands in
/// brackets, without numbers and the words of `EMPTY_WORDS`.
pub fn words_of(name: &str) -> Vec<String> {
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

/// A word with its vowels plain, so "Müster", "Muester" and "Muster" are one.
fn plain_vowels(word: &str) -> String {
    word.replace("ae", "a")
        .replace("oe", "o")
        .replace("ue", "u")
}

/// Whether two names are one: the shorter does not start with a word of a trade, and is the start
/// of the longer word by word, or one long word the longer begins with when its words are joined,
/// or both are a person (two to four words of letters) with the same first and last name.
pub fn alike(shorter: &[String], longer: &[String]) -> bool {
    let (shorter, longer) = if shorter.len() <= longer.len() {
        (shorter, longer)
    } else {
        (longer, shorter)
    };
    let Some(first) = shorter.first() else {
        return false;
    };
    if TRADE_WORDS.contains(&first.as_str()) || first.chars().count() < 3 {
        return false;
    }
    if longer.starts_with(shorter) {
        return true;
    }
    // A card prints a long name cut and joined: "BEISPIELGRUPP" is "Beispiel Gruppe Limited".
    if shorter.len() == 1
        && longer.len() >= 2
        && first.chars().count() >= 8
        && longer.concat().starts_with(first.as_str())
    {
        return true;
    }
    let person = |words: &[String]| {
        (2..=4).contains(&words.len())
            && words
                .iter()
                .all(|word| word.chars().all(char::is_alphabetic) && word.chars().count() >= 2)
    };
    person(shorter)
        && person(longer)
        && plain_vowels(first) == plain_vowels(&longer[0])
        && shorter.last().map(|word| plain_vowels(word))
            == longer.last().map(|word| plain_vowels(word))
}

/// A party as `merge_alike` weighs it.
struct Party {
    id: i64,
    name: String,
    words: Vec<String>,
    category: Option<i64>,
    by_owner: bool,
    bookings: i64,
    rule: Option<Option<i64>>,
    service: bool,
}

/// Whether a party's name is one of its spellings, so the app named it and may name it again.
pub fn named_by_app(conn: &Connection, party: i64, name: &str) -> rusqlite::Result<bool> {
    let folded = super::fold(name);
    let spellings: Vec<String> = conn
        .prepare("SELECT spelling FROM party_aliases WHERE party_id = ?1")?
        .query_map([party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(spellings
        .iter()
        .any(|spelling| super::fold(spelling) == folded))
}

/// The pairs of parties the owner keeps apart: parted by "Trennen", or a merge taken back.
/// The parties the owner parted, and the pairs whose merge the owner took back, both ways.
type Apart = (HashSet<i64>, HashSet<(i64, i64)>);

fn kept_apart(conn: &Connection) -> rusqlite::Result<Apart> {
    let mut parted = HashSet::new();
    let mut pairs = HashSet::new();
    let rows: Vec<(String, Option<String>)> = conn
        .prepare(
            "SELECT kind, detail FROM corrections
             WHERE (kind = 'split' AND undone_at IS NULL) OR (kind = 'merge' AND undone_at IS NOT NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (kind, detail) in rows {
        let Some(detail) =
            detail.and_then(|detail| serde_json::from_str::<serde_json::Value>(&detail).ok())
        else {
            continue;
        };
        let (Some(from), Some(into)) = (detail["from"].as_i64(), detail["into"].as_i64()) else {
            continue;
        };
        if kind == "split" {
            parted.extend([from, into]);
        } else {
            pairs.extend([(from, into), (into, from)]);
        }
    }
    Ok((parted, pairs))
}

/// Merges the parties whose names are alike (`alike`) once at each start, after the payees: into
/// the one with the owner's category, else the one with the most bookings, each merge a correction
/// "Rückgängig" takes back. Never a party the owner parted or a pair whose merge the owner took
/// back, never parties of two categories, of two categories by rule, or a payment service with a
/// shop. The merged party keeps the group's category, and a longer form of one name takes the
/// shortest, a store's name without card word and store number, unless the owner named it. Returns
/// how many were merged.
pub fn merge_alike(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let categories = crate::categorize::categories(conn)?;
    let (parted, apart) = kept_apart(conn)?;
    let rows: Vec<(i64, String, Option<i64>, bool, i64)> = conn
        .prepare(
            "SELECT p.id, p.name, p.category_id, coalesce(p.category_by = 'owner', 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id)
             FROM parties p
             WHERE EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id)
                OR EXISTS (SELECT 1 FROM documents d WHERE d.party_id = p.id)
             ORDER BY p.id",
        )?
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let parties: Vec<Party> = rows
        .into_iter()
        .filter(|(id, name, ..)| {
            !parted.contains(id) && name != super::CARD_SETTLEMENT && name != super::BANK_FEE
        })
        .map(|(id, name, category, by_owner, bookings)| Party {
            words: words_of(&name),
            rule: crate::categorize::by_rule(&name, false, &categories),
            service: crate::categorize::payment_service(&name),
            id,
            name,
            category,
            by_owner,
            bookings,
        })
        .collect();
    // Groups by joining every pair that is alike.
    let mut group: Vec<usize> = (0..parties.len()).collect();
    fn root(group: &mut [usize], mut at: usize) -> usize {
        while group[at] != at {
            group[at] = group[group[at]];
            at = group[at];
        }
        at
    }
    for a in 0..parties.len() {
        for b in a + 1..parties.len() {
            let (one, other) = (&parties[a], &parties[b]);
            if apart.contains(&(one.id, other.id))
                || one.service != other.service
                || matches!((one.rule, other.rule), (Some(a), Some(b)) if a != b)
                || !alike(&one.words, &other.words)
            {
                continue;
            }
            let (ra, rb) = (root(&mut group, a), root(&mut group, b));
            group[ra] = rb;
        }
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for at in 0..parties.len() {
        let r = root(&mut group, at);
        groups.entry(r).or_default().push(at);
    }
    let mut merged = 0;
    for members in groups.values().filter(|members| members.len() > 1) {
        let mut chosen: Vec<i64> = members
            .iter()
            .filter_map(|at| parties[*at].category)
            .collect();
        chosen.sort_unstable();
        chosen.dedup();
        if chosen.len() > 1 {
            continue;
        }
        let into = *members
            .iter()
            .max_by_key(|at| {
                let party = &parties[**at];
                (
                    party.by_owner,
                    party.category.is_some(),
                    party.bookings,
                    -party.id,
                )
            })
            .unwrap_or(&members[0]);
        for at in members.iter().filter(|at| **at != into) {
            super::merge(conn, parties[*at].id, parties[into].id, now)?;
            merged += 1;
        }
        let into = &parties[into];
        // The group's category, when the party it went into had none.
        if into.category.is_none()
            && let Some(category) = chosen.first()
        {
            conn.execute(
                "UPDATE parties SET category_id = ?2, category_by = 'model' WHERE id = ?1 AND category_id IS NULL",
                params![into.id, category],
            )?;
        }
        let shortest = members
            .iter()
            .map(|at| &parties[*at])
            .min_by_key(|party| (party.words.len(), party.name.len()))
            .unwrap_or(into);
        // A longer form of one name takes the shortest; a person keeps the name it has.
        let prefix = members
            .iter()
            .all(|at| parties[*at].words.starts_with(&shortest.words));
        let shortest = &shortest.name;
        if prefix && named_by_app(conn, into.id, &into.name)? {
            let name = crate::categorize::shop_of(&crate::naming::without_legal_form(
                &without_entities(shortest),
            ));
            if !name.is_empty() && name != into.name {
                conn.execute(
                    "UPDATE parties SET name = ?2 WHERE id = ?1",
                    params![into.id, name],
                )?;
            }
        }
    }
    Ok(merged)
}

/// Names a party by a spelling in use when its name is none (#117): the first spelling read became
/// the name, and a sender read better since ("Beispiel AG +49 40 …" now "Beispiel AG") or a
/// booking's other side names it now. The spellings in use are the other sides of its bookings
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
            let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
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

/// Names the party of a chain by the chain, unless the owner named it (#117). Once at each start,
/// after `refold` merged the chain's stores. Returns how many were named.
pub fn name_chains(conn: &Connection) -> rusqlite::Result<usize> {
    let mut named = 0;
    for chain in CHAINS {
        let parties: Vec<(i64, String)> = conn
            .prepare(
                "SELECT DISTINCT p.id, p.name FROM parties p JOIN party_aliases a ON a.party_id = p.id
                 WHERE a.folded = ?1 AND p.name <> ?2",
            )?
            .query_map(params![chain.key, chain.name], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (party, name) in parties {
            if named_by_app(conn, party, &name)? {
                named += conn.execute(
                    "UPDATE parties SET name = ?2 WHERE id = ?1",
                    params![party, chain.name],
                )?;
            }
        }
    }
    Ok(named)
}
