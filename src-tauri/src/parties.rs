//! Parties and their categories: who money goes to or comes from is one party however
//! it is spelled, and the party carries its category (knowledge/decision-parties.md).

mod categories;
pub mod chains;
mod joins;
pub mod near;
pub mod overview;
mod payees;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

#[cfg(test)]
use categories::SHOPPING_ADDED;
pub use categories::{
    Category, CategoryError, Choice, DEFAULT_CATEGORIES, DatabaseError, SHOPPING, Scope,
    add_category, add_shopping_once, category_of, choose_category, follow_party, list_categories,
    remove_category, rename_category, seed_categories,
};
pub(crate) use joins::of_spelling;
pub use joins::{UndoError, merge, refold, split, undo};
pub use payees::{
    BANK_FEE, CARD_SETTLEMENT, bought_at, card_settlement, payee_of, payees, payees_by_documents,
};

/// No name follows the key of a SEPA reference a bank prints into a purpose.
const SEPA_KEYS: &[&str] = &[
    "EREF:", "MREF:", "CRED:", "KREF:", "SVWZ+", "EREF+", "MREF+", "CRED+", "IBAN:", "BIC:",
];

/// The words of a card before a shop's name, as a bank prints a card payment.
const CARD_WORDS: &[&str] = &["visa", "mastercard", "girocard", "maestro", "debitk", "ec"];

/// A number this long before or after a shop's name is the number of its store.
const MIN_DIGITS_OF_A_STORE: usize = 3;

/// The party of a spelling: by its folded spelling, else by the IBAN beside it, else a new one,
/// which is made here. `None` for a spelling that names nobody.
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

/// Gives every booking without a party, and every filed document without one, its party. Returns
/// how many got one. No transaction of its own: it runs in the one of the stage that read or
/// filed the document.
pub fn assign(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    Ok(assign_bookings(conn, now)? + assign_documents(conn, now)?)
}

fn assign_bookings(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let bookings: Vec<(i64, String, String)> = conn
        .prepare("SELECT id, other_side, purpose FROM bookings WHERE party_id IS NULL AND other_side IS NOT NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut assigned = 0;
    for (id, other_side, purpose) in bookings {
        // A payment service paid someone else: that payee is the party.
        let found = match payee_of(&other_side, &purpose) {
            Some(payee) => party_of(conn, &payee, None, now)?,
            None => party_of(conn, &other_side, iban_in(&purpose).as_deref(), now)?,
        };
        if let Some(party) = found {
            conn.execute(
                "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
                params![id, party],
            )?;
            assigned += 1;
        }
    }
    Ok(assigned)
}

fn assign_documents(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let documents: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE party_id IS NULL AND kind IN ('invoice', 'receipt', 'payslip')")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut assigned = 0;
    for document in documents {
        let Some(sender) = Sender::of(conn, document)? else {
            continue;
        };
        if let Some(party) = party_of(conn, &sender.name, sender.iban.as_deref(), now)? {
            conn.execute(
                "UPDATE documents SET party_id = ?2 WHERE id = ?1",
                params![document, party],
            )?;
            assigned += 1;
        }
    }
    Ok(assigned)
}

/// A document follows its sender as read now: a document read again, or whose sender the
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
        let Some(sender) = Sender::of(conn, document)? else {
            continue;
        };
        let folded = fold(&sender.name);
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
        if let Some(other) = party_of(conn, &sender.name, sender.iban.as_deref(), now)?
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

/// The sender of a document as its name is cleaned, so a phone or an address beside it makes no
/// party of its own, with the IBAN the document names.
struct Sender {
    name: String,
    iban: Option<String>,
}

impl Sender {
    fn of(conn: &Connection, document: i64) -> rusqlite::Result<Option<Self>> {
        let chosen = crate::checks::chosen_of(conn, document)?;
        Ok(crate::naming::sender_of(&chosen).map(|name| Self {
            name,
            iban: chosen.get("iban").map(|seen| seen.value.clone()),
        }))
    }
}

/// The IBAN of the other side a booking names in its purpose, when its check sum holds.
fn iban_in(purpose: &str) -> Option<String> {
    crate::readers::parse::iban(purpose)
        .map(|found| found.chars().filter(|c| !c.is_whitespace()).collect())
}

/// The spelling of a party folded for matching: lower case, the legal form, what a card payment
/// puts around a shop's name, spaces and signs left out. A store of a chain folds to the chain.
/// Empty for a spelling that names nobody.
pub fn fold(spelling: &str) -> String {
    if is_reference(spelling) {
        return String::new();
    }
    let spelling = near::without_entities(spelling);
    let shop = shop_name(&crate::naming::without_legal_form(&spelling));
    if let Some(chain) = chains::chain_of(&shop) {
        return chain.key.to_owned();
    }
    // Once more: without the number of its store, a shop's name can end in a legal form.
    crate::naming::without_legal_form(&shop)
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// The name of a shop without what a card payment puts around it: a card before it, the
/// number of the store before or after it, a thanks ("sagt danke") and the word "station" of a
/// filling station. "01126 SHOP", "VISA SHOP 00626" and "SHOP SAGT DANKE 035041" are one shop.
pub(crate) fn shop_name(spelling: &str) -> String {
    let lower = spelling.to_lowercase();
    let number = |word: &str| {
        word.len() >= MIN_DIGITS_OF_A_STORE && word.chars().all(|c| c.is_ascii_digit() || c == '-')
    };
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

/// Whether a spelling is a SEPA reference and so no party at all.
fn is_reference(spelling: &str) -> bool {
    let upper = spelling.trim_start().to_uppercase();
    SEPA_KEYS.iter().any(|key| upper.starts_with(key))
}

#[cfg(test)]
mod tests;
