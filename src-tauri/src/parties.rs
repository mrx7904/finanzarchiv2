//! Parties and their categories (FA-30, #25): who money goes to or comes from is one party however
//! it is spelled, and the party carries its category (knowledge/decision-parties.md).

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

/// The categories a new archive starts with, chosen for everyday money (the owner asked for 20 to
/// 30 that can be changed and extended in the app, 2026-11-26). Money in first.
pub const DEFAULT_CATEGORIES: &[(&str, &str)] = &[
    ("Gehalt und Lohn", "in"),
    ("Rente und Sozialleistungen", "in"),
    ("Erstattungen", "in"),
    ("Zinsen und Erträge", "in"),
    ("Sonstige Einnahmen", "in"),
    ("Miete und Wohnen", "out"),
    ("Strom und Heizung", "out"),
    ("Internet und Telefon", "out"),
    ("Versicherungen", "out"),
    ("Lebensmittel", "out"),
    ("Drogerie und Haushalt", "out"),
    ("Restaurant und Café", "out"),
    ("Auto und Tanken", "out"),
    ("Bus und Bahn", "out"),
    ("Gesundheit und Apotheke", "out"),
    ("Kleidung", "out"),
    (SHOPPING, "out"),
    ("Freizeit und Hobby", "out"),
    ("Reisen und Urlaub", "out"),
    ("Abos und Medien", "out"),
    ("Bildung", "out"),
    ("Kinder", "out"),
    ("Geschenke und Spenden", "out"),
    ("Steuern und Abgaben", "out"),
    ("Bankgebühren", "out"),
    ("Kredit und Tilgung", "out"),
    ("Bargeld", "out"),
    ("Sparen und Anlegen", "out"),
    ("Sonstige Ausgaben", "out"),
];

/// The category of retailers with mixed goods and of electronics (#121): Amazon, eBay, a market of
/// electronics. Before it they stood in "Sonstige Ausgaben", which then held most of the spending
/// of a year without saying anything.
pub const SHOPPING: &str = "Einkäufe und Elektronik";

/// The setting that marks the category of #121 as added to an archive of before.
const SHOPPING_ADDED: &str = "categories.shopping_added";

/// Adds "Einkäufe und Elektronik" once to an archive of before #121, after "Kleidung" as in a new
/// one. Never again once the owner renamed or removed it, never twice by name.
pub fn add_shopping_once(conn: &Connection) -> rusqlite::Result<bool> {
    // An archive whose migrations stopped before #25 has nothing to add to.
    let tables: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name IN ('categories', 'settings')",
        [],
        |row| row.get(0),
    )?;
    if tables < 2 {
        return Ok(false);
    }
    let done: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [SHOPPING_ADDED],
            |row| row.get(0),
        )
        .optional()?;
    if done.is_some() {
        return Ok(false);
    }
    let have: i64 = conn.query_row(
        "SELECT count(*) FROM categories WHERE lower(name) = lower(?1)",
        [SHOPPING],
        |row| row.get(0),
    )?;
    let added = have == 0;
    if added {
        let after: Option<i64> = conn
            .query_row(
                "SELECT position FROM categories WHERE coalesce(rule_key, name) = 'Kleidung' AND direction = 'out'",
                [],
                |row| row.get(0),
            )
            .optional()?;
        let position = match after {
            Some(position) => position + 1,
            None => conn.query_row(
                "SELECT coalesce(max(position), 0) + 1 FROM categories",
                [],
                |row| row.get(0),
            )?,
        };
        conn.execute(
            "UPDATE categories SET position = position + 1 WHERE position >= ?1",
            [position],
        )?;
        conn.execute(
            "INSERT INTO categories (name, direction, position, rule_key) VALUES (?1, 'out', ?2, ?1)",
            params![SHOPPING, position],
        )?;
    }
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [SHOPPING_ADDED],
    )?;
    Ok(added)
}

/// Fills the categories once, when the archive has none.
pub fn seed_categories(conn: &Connection) -> rusqlite::Result<usize> {
    // An archive whose migrations stopped before #25 has no table to fill.
    let table: i64 = conn.query_row(
        "SELECT count(*) FROM sqlite_master WHERE type = 'table' AND name = 'categories'",
        [],
        |row| row.get(0),
    )?;
    if table == 0 {
        return Ok(0);
    }
    let have: i64 = conn.query_row("SELECT count(*) FROM categories", [], |row| row.get(0))?;
    if have > 0 {
        return Ok(0);
    }
    for (position, (name, direction)) in DEFAULT_CATEGORIES.iter().enumerate() {
        conn.execute(
            "INSERT INTO categories (name, direction, position, rule_key) VALUES (?1, ?2, ?3, ?1)",
            params![name, direction, i64::try_from(position).unwrap_or(i64::MAX)],
        )?;
    }
    Ok(DEFAULT_CATEGORIES.len())
}

/// Why a change of the categories was not taken. German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CategoryError {
    #[error("Eine Kategorie braucht einen Namen.")]
    Empty,
    #[error("Die Kategorie „{0}“ gibt es schon.")]
    Taken(String),
    #[error(transparent)]
    Database(#[from] DatabaseError),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Datenbank")]
pub struct DatabaseError;

impl From<rusqlite::Error> for CategoryError {
    fn from(_: rusqlite::Error) -> Self {
        Self::Database(DatabaseError)
    }
}

fn clean_name(name: &str) -> Result<String, CategoryError> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err(CategoryError::Empty);
    }
    Ok(name)
}

fn taken(conn: &Connection, name: &str, other_than: Option<i64>) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            // Also the key of a renamed category (#151): two categories would answer to one rule.
            "SELECT id FROM categories WHERE lower(name) = lower(?1) OR lower(rule_key) = lower(?1)",
            [name],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        .is_some_and(|id| Some(id) != other_than))
}

/// Adds a category at the end of its direction.
pub fn add_category(conn: &Connection, name: &str, direction: &str) -> Result<i64, CategoryError> {
    let name = clean_name(name)?;
    if taken(conn, &name, None)? {
        return Err(CategoryError::Taken(name));
    }
    let direction = if direction == "in" { "in" } else { "out" };
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES (?1, ?2, (SELECT coalesce(max(position), 0) + 1 FROM categories))",
        params![name, direction],
    )?;
    Ok(conn.last_insert_rowid())
}

pub fn rename_category(conn: &Connection, id: i64, name: &str) -> Result<(), CategoryError> {
    let name = clean_name(name)?;
    if taken(conn, &name, Some(id))? {
        return Err(CategoryError::Taken(name));
    }
    conn.execute(
        "UPDATE categories SET name = ?2 WHERE id = ?1",
        params![id, name],
    )?;
    Ok(())
}

/// Removes a category. Parties and bookings that carried it carry none, the owner's choices for it
/// stay in the corrections.
pub fn remove_category(conn: &Connection, id: i64) -> Result<(), CategoryError> {
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE parties SET category_id = NULL WHERE category_id = ?1",
        [id],
    )?;
    tx.execute(
        "UPDATE bookings SET category_id = NULL WHERE category_id = ?1",
        [id],
    )?;
    tx.execute(
        "UPDATE corrections SET category_id = NULL WHERE category_id = ?1",
        [id],
    )?;
    tx.execute("DELETE FROM categories WHERE id = ?1", [id])?;
    tx.commit()?;
    Ok(())
}

/// The party of every settlement of a credit card (#105): no shop and no fee, so it has no category.
pub const CARD_SETTLEMENT: &str = "Kreditkartenabrechnung";

/// Whether a purpose settles a credit card: "MASTERCARD Abrechnung", "Kreditkartenabrechnung" (#105).
pub fn card_settlement(purpose: &str) -> bool {
    let lower = purpose.to_lowercase();
    [
        "mastercard abrechnung",
        "visa abrechnung",
        "kreditkartenabrechnung",
        "abrechnung kreditkarte",
        "kreditkarten-abrechnung",
    ]
    .iter()
    .any(|words| lower.contains(words))
}

/// The party of every fee a bank books on its own, beside the purchase it charges for (#105).
pub const BANK_FEE: &str = "Bankentgelt";

/// Whether a purpose is a fee of the bank: "AUSLANDSEINSATZENTGELT VISA CARD", "Kontoführungsentgelt" (#105).
pub fn bank_fee(purpose: &str) -> bool {
    let lower = purpose.to_lowercase();
    [
        "auslandseinsatzentgelt",
        "fremdwährungsentgelt",
        "fremdwaehrungsentgelt",
        "kontoführungsentgelt",
        "kontofuehrungsentgelt",
        "kartenentgelt",
        "abschlussentgelt",
    ]
    .iter()
    .any(|words| lower.contains(words))
}

/// The keys of the SEPA references a bank prints into a purpose: no name follows them (#98).
const SEPA_KEYS: &[&str] = &[
    "EREF:", "MREF:", "CRED:", "KREF:", "SVWZ+", "EREF+", "MREF+", "CRED+", "IBAN:", "BIC:",
];

/// Whether a spelling is a SEPA reference and so no party at all (#98).
fn is_reference(spelling: &str) -> bool {
    let upper = spelling.trim_start().to_uppercase();
    SEPA_KEYS.iter().any(|key| upper.starts_with(key))
}

/// The words of a card before a shop's name, as a bank prints a card payment (#98).
const CARD_WORDS: &[&str] = &["visa", "mastercard", "girocard", "maestro", "debitk", "ec"];

/// The name of a shop without what a card payment puts around it (#98): a card before it, the
/// number of the store before or after it, a thanks ("sagt danke") and the word "station" of a
/// filling station. "01126 SHOP", "VISA SHOP 00626" and "SHOP SAGT DANKE 035041" are one shop.
pub(crate) fn shop_name(spelling: &str) -> String {
    let lower = spelling.to_lowercase();
    let number =
        |word: &str| word.len() >= 3 && word.chars().all(|c| c.is_ascii_digit() || c == '-');
    let mut words: Vec<&str> = lower.split_whitespace().collect();
    while words.len() > 1 && (CARD_WORDS.contains(&words[0]) || number(words[0])) {
        words.remove(0);
    }
    if let Some(at) = words.iter().skip(1).position(|word| number(word)) {
        words.truncate(at + 1);
    }
    if let Some(at) = words
        .windows(2)
        .position(|pair| pair[0] == "sagt" && ["danke", "vielen"].contains(&pair[1]))
        .filter(|at| *at > 0)
    {
        words.truncate(at);
    }
    while words.len() > 1
        && words
            .last()
            .is_some_and(|word| ["station", "-"].contains(word))
    {
        words.pop();
    }
    words.join(" ")
}

/// The spelling of a party folded for matching: lower case, the legal form, what a card payment puts
/// around a shop's name (#98), spaces and signs left out; a store of a chain folds to the chain (#117).
pub fn fold(spelling: &str) -> String {
    if is_reference(spelling) {
        return String::new();
    }
    // An entity an export left ("+amp,") is its sign, and a store of a chain is the chain (#117).
    let spelling = near::without_entities(spelling);
    let shop = shop_name(&crate::naming::without_legal_form(&spelling));
    if let Some(chain) = near::chain_of(&shop) {
        return chain.key.to_owned();
    }
    crate::naming::without_legal_form(&shop)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Folds every spelling again since folding knows the words of a card payment (#98), once at each
/// start, and merges the parties whose spellings now fold alike into the one the owner gave a
/// category, else the one with the most bookings. A party the owner parted keeps its spellings as
/// they were. Each merge is a correction the owner can take back. Returns how many were merged.
pub fn refold(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let aliases: Vec<(i64, i64, String, String)> = conn
        .prepare("SELECT id, party_id, spelling, folded FROM party_aliases ORDER BY id")?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    if aliases
        .iter()
        .all(|(_, _, spelling, folded)| folded.contains('#') || fold(spelling) == *folded)
    {
        return Ok(0);
    }
    let mut parted: std::collections::HashSet<i64> = std::collections::HashSet::new();
    for detail in conn
        .prepare("SELECT detail FROM corrections WHERE kind = 'split' AND undone_at IS NULL")?
        .query_map([], |row| row.get::<_, Option<String>>(0))?
    {
        if let Some(detail) =
            detail?.and_then(|detail| serde_json::from_str::<serde_json::Value>(&detail).ok())
        {
            parted.extend(
                ["from", "into"]
                    .iter()
                    .filter_map(|key| detail[key].as_i64()),
            );
        }
    }
    let mut groups: std::collections::BTreeMap<String, Vec<(i64, i64, String)>> =
        std::collections::BTreeMap::new();
    for (id, party, spelling, folded) in aliases {
        if folded.contains('#') {
            continue;
        }
        let refolded = fold(&spelling);
        let key = if refolded.is_empty() || parted.contains(&party) {
            folded.clone()
        } else {
            refolded
        };
        groups.entry(key).or_default().push((id, party, folded));
    }
    let weight = |party: i64| -> rusqlite::Result<(bool, i64)> {
        conn.query_row(
            "SELECT category_by = 'owner', (SELECT count(*) FROM bookings b WHERE b.party_id = p.id) FROM parties p WHERE p.id = ?1",
            [party],
            |row| Ok((row.get::<_, Option<bool>>(0)?.unwrap_or(false), row.get(1)?)),
        )
    };
    let mut merged = 0;
    for (key, members) in &groups {
        let mut parties: Vec<i64> = members.iter().map(|(_, party, _)| *party).collect();
        parties.sort_unstable();
        parties.dedup();
        // Two parties with different categories of the owner stay two (#148): one choice of the owner was lost.
        let owners: std::collections::BTreeSet<Option<i64>> = parties
            .iter()
            .map(|party| {
                conn.query_row(
                    "SELECT category_id FROM parties WHERE id = ?1 AND category_by = 'owner'",
                    [party],
                    |row| row.get::<_, Option<i64>>(0),
                )
                .optional()
            })
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .flatten()
            .collect();
        if parties.len() > 1 && owners.len() <= 1 {
            let mut weighted = parties
                .iter()
                .map(|party| Ok((weight(*party)?, *party)))
                .collect::<rusqlite::Result<Vec<_>>>()?;
            weighted.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            let into = weighted[0].1;
            for (_, from) in &weighted[1..] {
                merge(conn, *from, into, now)?;
                merged += 1;
            }
        }
        // One spelling keeps the key. The others of the group stay as spellings of the party, marked so
        // they match nothing of their own.
        let (keep, _, folded) = &members[0];
        for (id, _, _) in &members[1..] {
            conn.execute(
                "UPDATE party_aliases SET folded = ?2 || '#' || id WHERE id = ?1",
                params![id, key],
            )?;
        }
        if folded != key {
            conn.execute(
                "UPDATE party_aliases SET folded = '#' || id WHERE id = ?1",
                [keep],
            )?;
        }
    }
    for (key, members) in &groups {
        conn.execute(
            "UPDATE party_aliases SET folded = ?2 WHERE id = ?1 AND folded <> ?2",
            params![members[0].0, key],
        )?;
    }
    Ok(merged)
}

/// The party of a spelling: by its folded spelling, else by the IBAN beside it, else a new one.
pub fn party_of(
    conn: &Connection,
    spelling: &str,
    iban: Option<&str>,
    now: Timestamp,
) -> rusqlite::Result<Option<i64>> {
    let folded = fold(spelling);
    if folded.is_empty() {
        return Ok(None);
    }
    if let Some(id) = conn
        .query_row(
            "SELECT party_id FROM party_aliases WHERE folded = ?1",
            [&folded],
            |row| row.get(0),
        )
        .optional()?
    {
        return Ok(Some(id));
    }
    let by_iban: Option<i64> = match iban {
        Some(iban) => conn
            .query_row(
                "SELECT party_id FROM party_aliases WHERE iban = ?1 LIMIT 1",
                [iban],
                |row| row.get(0),
            )
            .optional()?,
        None => None,
    };
    let party = match by_iban {
        Some(party) => party,
        None => {
            let name = crate::naming::without_legal_form(spelling);
            conn.execute(
                "INSERT INTO parties (name, created_at) VALUES (?1, ?2)",
                params![name.trim(), now.to_string()],
            )?;
            conn.last_insert_rowid()
        }
    };
    conn.execute(
        "INSERT INTO party_aliases (party_id, folded, spelling, iban) VALUES (?1, ?2, ?3, ?4)",
        params![party, folded, spelling.trim(), iban],
    )?;
    Ok(Some(party))
}

/// The IBAN of the other side a booking names in its purpose, when its check sum holds.
fn iban_in(purpose: &str) -> Option<String> {
    crate::readers::parse::iban(purpose)
        .map(|found| found.chars().filter(|c| !c.is_whitespace()).collect())
}

/// Gives every booking without a party, and every filed document without one, its party. Returns
/// how many got one.
pub fn assign(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    // Runs in the transaction of its caller: the stage that read or filed the document.
    let tx = conn;
    let bookings: Vec<(i64, String, String)> = tx
        .prepare("SELECT id, other_side, purpose FROM bookings WHERE party_id IS NULL AND other_side IS NOT NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut assigned = 0;
    for (id, other_side, purpose) in bookings {
        // A payment service paid someone else: that payee is the party (#43).
        let found = match payee_of(&other_side, &purpose) {
            Some(payee) => party_of(tx, &payee, None, now)?,
            None => party_of(tx, &other_side, iban_in(&purpose).as_deref(), now)?,
        };
        if let Some(party) = found {
            tx.execute(
                "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
                params![id, party],
            )?;
            assigned += 1;
        }
    }
    let documents: Vec<i64> = tx
        .prepare("SELECT id FROM documents WHERE party_id IS NULL AND kind IN ('invoice', 'receipt', 'payslip')")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for document in documents {
        let chosen = crate::checks::chosen(&crate::checks::values(tx, document)?);
        // The sender as its name is cleaned (#110), so a phone or an address beside it makes no
        // party of its own. Spellings of bookings are folded as before.
        let Some(sender) = crate::naming::sender_of(&chosen) else {
            continue;
        };
        let iban = chosen.get("iban").map(|seen| seen.value.clone());
        if let Some(party) = party_of(tx, &sender, iban.as_deref(), now)? {
            tx.execute(
                "UPDATE documents SET party_id = ?2 WHERE id = ?1",
                params![document, party],
            )?;
            assigned += 1;
        }
    }
    Ok(assigned)
}

/// A document follows its sender as read now (#117): a document read again, or whose sender the
/// owner corrected, belongs to the party of that sender when its party has no spelling of it. Once
/// at each start, after the documents were read again. Returns how many moved.
pub fn follow_senders(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let documents: Vec<(i64, i64)> = conn
        .prepare(
            "SELECT id, party_id FROM documents WHERE party_id IS NOT NULL AND kind IN ('invoice', 'receipt', 'payslip')",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = 0;
    for (document, party) in documents {
        let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
        let Some(sender) = crate::naming::sender_of(&chosen) else {
            continue;
        };
        let folded = fold(&sender);
        if folded.is_empty() {
            continue;
        }
        let spelled: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM party_aliases WHERE party_id = ?1 AND (folded = ?2 OR folded LIKE ?2 || '#%'))",
            params![party, folded],
            |row| row.get(0),
        )?;
        if spelled {
            continue;
        }
        let iban = chosen.get("iban").map(|seen| seen.value.clone());
        if let Some(other) = party_of(conn, &sender, iban.as_deref(), now)?
            && other != party
        {
            moved += conn.execute(
                "UPDATE documents SET party_id = ?2 WHERE id = ?1",
                params![document, other],
            )?;
        }
    }
    Ok(moved)
}

static PAYEE_BEFORE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"\.\s+([^,.\s][^,]*?),\s*Ihr\b")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
// The bank wraps a purpose at a fixed width and so may split a word: "Ihr Einka uf bei" (seen by the
// owner on 2026-12-02, a tip booking that kept the link of another seller's receipt). Each letter of
// the three words may stand apart from the next by one space.
static PAYEE_AFTER: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(
        r"(?i)\bI ?h ?r\s+E ?i ?n ?k ?a ?u ?f\s+b ?e ?i\s+(.+?)(?:\s+(?:EREF|MREF|CRED|IBAN|BIC)\b|$)",
    )
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The shop of a card payment a payment service took at the till, as the bank prints it (#111):
/// "Beispiel Bar/Beispielstr. 1/Koeln/DE 02.04.2026 um 01:06:50 Uhr …", and abroad with the time
/// of the place (#116): "Beispiel Shop/BEISPIELSTADT/NL/1 30.01.2026 / 12:31 Ortszeit …".
static PAYEE_AT_TILL: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"^\s*([^/]+?)\s*/.*\b\d{2}\.\d{2}\.\d{4}\s+(?:um\s+|/\s*)\d{2}:\d{2}")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
/// The shop a card paid over PayPal, named after the service by the card: "VISA PAYPAL *BEISPIEL" (#111).
static PAYEE_AFTER_STAR: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"(?i)\bpaypal\s*\*\s*(\S.*)$")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The payee of a booking of a payment service, as its bank prints it: "… .PP/. Beispiel Musik,
/// Ihr Einkauf bei Beispiel Musik EREF: …", the shop at the till of a card payment over a payment
/// service and the shop after "PAYPAL *" of a card. `None` for a booking of anyone else.
pub fn payee_of(other_side: &str, purpose: &str) -> Option<String> {
    // The settlement of a credit card is the sum of its purchases, never the bank's fee, and a fee
    // of the bank booked beside a purchase is no part of the shop (#105).
    if card_settlement(purpose) {
        return Some(CARD_SETTLEMENT.to_owned());
    }
    if bank_fee(purpose) {
        return Some(BANK_FEE.to_owned());
    }
    if !crate::categorize::payment_service(other_side) {
        return None;
    }
    let found = PAYEE_BEFORE
        .captures(purpose)
        .or_else(|| PAYEE_AFTER.captures(purpose))
        .map(|found| {
            // A purpose without the payee's name runs on into the SEPA references (#98).
            let named = SEPA_KEYS
                .iter()
                .filter_map(|key| found[1].find(key))
                .min()
                .map_or(&found[1], |at| &found[1][..at]);
            named
                .trim()
                .trim_end_matches(['…', '.', ','])
                .trim()
                .to_owned()
        })
        .or_else(|| {
            PAYEE_AT_TILL
                .captures(purpose)
                .or_else(|| PAYEE_AFTER_STAR.captures(other_side))
                .map(|found| found[1].trim().to_owned())
        })?;
    (found.chars().any(char::is_alphabetic)
        && !is_reference(&found)
        && !crate::categorize::payment_service(&found))
    .then_some(found)
}

/// The shop a PayPal booking names after "Ihr Einkauf bei" (#168), the SEPA references behind it left out. `None`
/// when the purpose prints the words without a name.
pub fn bought_at(purpose: &str) -> Option<String> {
    let found = PAYEE_AFTER.captures(purpose)?;
    let named = SEPA_KEYS
        .iter()
        .filter_map(|key| found[1].find(key))
        .min()
        .map_or(&found[1], |at| &found[1][..at]);
    let named = named.trim().trim_end_matches(['…', '.', ',']).trim();
    (named.chars().any(char::is_alphabetic) && !is_reference(named)).then(|| named.to_owned())
}

/// The bookings of a payment service that were given the service as their party get their payee
/// (#43), once. Returns how many.
pub fn payees(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let bookings: Vec<(i64, String, String)> = conn
        .prepare(
            "SELECT b.id, coalesce(b.other_side, ''), b.purpose FROM bookings b JOIN parties p ON p.id = b.party_id
             WHERE b.other_side IS NOT NULL AND b.category_id IS NULL",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = 0;
    for (id, other_side, purpose) in bookings {
        let Some(payee) = payee_of(&other_side, &purpose) else {
            // A booking once given a SEPA reference as its payee goes back to its other side (#98).
            let on_reference: Option<String> = conn
                .query_row(
                    "SELECT p.name FROM bookings b JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            if on_reference.is_some_and(|name| is_reference(&name))
                && let Some(party) = party_of(conn, &other_side, None, now)?
            {
                moved += conn.execute(
                    "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
                    params![id, party],
                )?;
            }
            continue;
        };
        let Some(party) = party_of(conn, &payee, None, now)? else {
            continue;
        };
        moved += conn.execute(
            "UPDATE bookings SET party_id = ?2 WHERE id = ?1 AND party_id IS NOT ?2",
            params![id, party],
        )?;
    }
    Ok(moved)
}

/// A booking of a payment service whose purpose names no payee takes the party of the invoice or
/// receipt linked to it (#111): a PayPal mail names its seller, and its seller's invoice paid by
/// the same booking does too. Only when the linked documents name one party, the seller's invoice
/// before the PayPal mail paired with it, and only a booking without a category of its own. Once
/// at each start. Returns how many moved.
pub fn payees_by_documents(conn: &Connection) -> rusqlite::Result<usize> {
    let bookings: Vec<(i64, String)> = conn
        .prepare(
            "SELECT b.id, p.name FROM bookings b JOIN parties p ON p.id = b.party_id
             WHERE b.category_id IS NULL AND b.replaced_by IS NULL
               AND EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut moved = 0;
    for (booking, name) in bookings {
        if !crate::categorize::payment_service(&name) {
            continue;
        }
        // The parties of the linked documents, a PayPal mail paired with an invoice last.
        let found: Vec<(i64, String, bool)> = conn
            .prepare(
                "SELECT DISTINCT d.party_id, q.name,
                    EXISTS (SELECT 1 FROM receipts_of r WHERE r.receipt_id = d.id AND r.undone_at IS NULL)
                 FROM links l JOIN documents d ON d.id = l.document_id JOIN parties q ON q.id = d.party_id
                 WHERE l.booking_id = ?1 AND l.undone_at IS NULL AND d.kind IN ('invoice', 'receipt')",
            )?
            .query_map([booking], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let named: Vec<&(i64, String, bool)> = found
            .iter()
            .filter(|(_, name, _)| !crate::categorize::payment_service(name))
            .collect();
        let mut parties: Vec<i64> = named
            .iter()
            .filter(|(_, _, paired)| !paired)
            .map(|(party, _, _)| *party)
            .collect();
        if parties.is_empty() {
            parties = named.iter().map(|(party, _, _)| *party).collect();
        }
        parties.sort_unstable();
        parties.dedup();
        if let [party] = parties[..] {
            moved += conn.execute(
                "UPDATE bookings SET party_id = ?2 WHERE id = ?1 AND party_id IS NOT ?2",
                params![booking, party],
            )?;
        }
    }
    Ok(moved)
}

/// The category of a booking: its own, else its party's.
pub fn category_of(conn: &Connection, booking: i64) -> rusqlite::Result<Option<i64>> {
    conn.query_row(
        "SELECT iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
        [booking],
        |row| row.get(0),
    )
}

/// The owner's category for one booking, or with `for_party` for all of its party ("Für alle von …").
pub fn choose_category(
    conn: &Connection,
    booking: i64,
    category: Option<i64>,
    for_party: bool,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    let party: Option<i64> = tx.query_row(
        "SELECT party_id FROM bookings WHERE id = ?1",
        [booking],
        |row| row.get(0),
    )?;
    match (for_party, party) {
        (true, Some(party)) => {
            tx.execute(
                // The owner's choice, also of none, is never changed by the model (#43).
                "UPDATE parties SET category_id = ?2, category_by = 'owner' WHERE id = ?1",
                params![party, category],
            )?;
            // The booking follows its party from now on.
            tx.execute(
                "UPDATE bookings SET category_id = NULL, no_category = 0 WHERE id = ?1",
                [booking],
            )?;
            tx.execute(
                "INSERT INTO corrections (kind, party_id, booking_id, category_id, made_at) VALUES ('party-category', ?1, ?2, ?3, ?4)",
                params![party, booking, category, now.to_string()],
            )?;
        }
        _ => {
            // "Keine" for one booking holds against its party's category (#149).
            tx.execute(
                "UPDATE bookings SET category_id = ?2, no_category = ?2 IS NULL WHERE id = ?1",
                params![booking, category],
            )?;
            tx.execute(
                "INSERT INTO corrections (kind, party_id, booking_id, category_id, made_at) VALUES ('booking-category', ?1, ?2, ?3, ?4)",
                params![party, booking, category, now.to_string()],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}

/// Merges `from` into `into`: its spellings, bookings and documents go over, and the change is a
/// correction that `undo` takes back. Returns the id of the correction.
pub fn merge(conn: &Connection, from: i64, into: i64, now: Timestamp) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let ids = |sql: &str| -> rusqlite::Result<Vec<i64>> {
        tx.prepare(sql)?
            .query_map([from], |row| row.get(0))?
            .collect()
    };
    let aliases = ids("SELECT id FROM party_aliases WHERE party_id = ?1")?;
    let bookings = ids("SELECT id FROM bookings WHERE party_id = ?1")?;
    let documents = ids("SELECT id FROM documents WHERE party_id = ?1")?;
    let category: Option<i64> = tx.query_row(
        "SELECT category_id FROM parties WHERE id = ?1",
        [from],
        |row| row.get(0),
    )?;
    tx.execute(
        "UPDATE party_aliases SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    tx.execute(
        "UPDATE bookings SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    tx.execute(
        "UPDATE documents SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    // The invoices the absorbed person paid (#166) are paid by the merged one.
    tx.execute(
        "UPDATE paid_by SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    // A rule of "Künftig immer" follows its payee (#160).
    tx.execute(
        "UPDATE move_rules SET party_id = ?2 WHERE party_id = ?1",
        params![from, into],
    )?;
    // What the owner said of the party absorbed goes with it (#148): "Braucht keinen Beleg" and "ist keine".
    tx.execute(
        "UPDATE parties SET needs_no_document = max(needs_no_document, (SELECT needs_no_document FROM parties WHERE id = ?1)) WHERE id = ?2",
        params![from, into],
    )?;
    tx.execute(
        "INSERT OR IGNORE INTO recurring_none (party_id, incoming, rhythm, since, decided_at)
         SELECT ?2, incoming, rhythm, since, decided_at FROM recurring_none WHERE party_id = ?1",
        params![from, into],
    )?;
    let detail = serde_json::json!({ "from": from, "into": into, "aliases": aliases, "bookings": bookings, "documents": documents, "category": category });
    tx.execute(
        "INSERT INTO corrections (kind, party_id, detail, made_at) VALUES ('merge', ?1, ?2, ?3)",
        params![into, detail.to_string(), now.to_string()],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

/// Splits one spelling off its party into a party of its own, with the bookings of that spelling.
pub fn split(conn: &Connection, alias: i64, now: Timestamp) -> rusqlite::Result<i64> {
    let tx = conn.unchecked_transaction()?;
    let (from, spelling, folded): (i64, String, String) = tx.query_row(
        "SELECT party_id, spelling, folded FROM party_aliases WHERE id = ?1",
        [alias],
        |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
    )?;
    tx.execute(
        "INSERT INTO parties (name, created_at) VALUES (?1, ?2)",
        params![
            crate::naming::without_legal_form(&spelling),
            now.to_string()
        ],
    )?;
    let into = tx.last_insert_rowid();
    tx.execute(
        "UPDATE party_aliases SET party_id = ?2 WHERE id = ?1",
        params![alias, into],
    )?;
    let bookings: Vec<i64> = tx
        .prepare("SELECT id, other_side FROM bookings WHERE party_id = ?1")?
        .query_map([from], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, Option<String>>(1)?))
        })?
        // A spelling `refold` marked ("key#id") matches nothing by its key (#149): its bookings are those of that
        // very spelling.
        .filter_map(|row| match row {
            Ok((id, Some(other))) if of_spelling(&other, &spelling, &folded) => Some(Ok(id)),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .collect::<rusqlite::Result<_>>()?;
    for booking in &bookings {
        tx.execute(
            "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
            params![booking, into],
        )?;
    }
    let detail = serde_json::json!({ "from": from, "into": into, "aliases": [alias], "bookings": bookings, "documents": [] });
    tx.execute(
        "INSERT INTO corrections (kind, party_id, detail, made_at) VALUES ('split', ?1, ?2, ?3)",
        params![into, detail.to_string(), now.to_string()],
    )?;
    let id = tx.last_insert_rowid();
    tx.commit()?;
    Ok(id)
}

/// Whether a text of a booking or a document is of a spelling: by its folded key, or, for a spelling
/// marked by `refold`, by the spelling itself.
pub(crate) fn of_spelling(text: &str, spelling: &str, folded: &str) -> bool {
    if folded.contains('#') {
        text.trim().eq_ignore_ascii_case(spelling.trim())
    } else {
        fold(text) == folded
    }
}

/// Takes a merge or split back: what moved goes back where it came from.
pub fn undo(conn: &Connection, correction: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let row: Option<(String, String)> = tx
        .query_row(
            "SELECT kind, detail FROM corrections WHERE id = ?1 AND undone_at IS NULL AND kind IN ('merge', 'split')",
            [correction],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((_, detail)) = row else {
        return Ok(false);
    };
    let detail: serde_json::Value = serde_json::from_str(&detail).unwrap_or_default();
    let from = detail["from"].as_i64().unwrap_or_default();
    let list = |key: &str| -> Vec<i64> {
        detail[key]
            .as_array()
            .map(|items| items.iter().filter_map(serde_json::Value::as_i64).collect())
            .unwrap_or_default()
    };
    for (table, key) in [
        ("party_aliases", "aliases"),
        ("bookings", "bookings"),
        ("documents", "documents"),
    ] {
        for id in list(key) {
            tx.execute(
                &format!("UPDATE {table} SET party_id = ?2 WHERE id = ?1"),
                params![id, from],
            )?;
        }
    }
    tx.execute(
        "UPDATE corrections SET undone_at = ?2 WHERE id = ?1",
        params![correction, now.to_string()],
    )?;
    tx.commit()?;
    Ok(true)
}

pub mod near;
pub mod overview;

#[cfg(test)]
mod tests;
