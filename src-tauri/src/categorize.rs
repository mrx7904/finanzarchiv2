//! Categories by the model: every party without a category gets one of the archive's
//! categories, or none, from the local model. A category the owner chose is never changed
//! (`parties.category_by`), and a party is asked once.

mod again;
mod question;
mod rules;
mod words;

use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::{Connection, params};

pub use again::{ask_again_once, ask_other_again_once, rules_over_model};
pub(crate) use again::{is_done, mark_done};
pub(crate) use question::shop_of;
pub use question::{ask, context_of, prompt};
pub use rules::{by_rule, cash_machine, payment_service, rule_of};

use crate::archive::Opened;
use crate::money::Cents;
use crate::ollama::LocalModel;
#[cfg(test)]
use {
    crate::ollama::ModelError,
    question::{SYSTEM, hint},
    rules::looks_like_fees,
};

const FIRST_PASS_AFTER: Duration = Duration::from_secs(90);
const PASS_EVERY: Duration = Duration::from_secs(600);
const PARTIES_OF_A_PASS: u32 = 40;

/// The categories as the rules and the model get them: id, key and direction ("in" or "out").
pub type Categories = [(i64, String, String)];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub party: i64,
    pub name: String,
    pub outgoing: u32,
    pub incoming: u32,
    /// The most frequent amount and how often it came.
    pub typical: Option<(Cents, u32)>,
    pub rhythm: Option<&'static str>,
    pub kinds: Vec<String>,
    pub purposes: Vec<String>,
    pub senders: Vec<String>,
}

/// A pass a while after the start, then one after another until no party waits, and again later.
/// A pass that fails is written to the log and waits for the next time, as a model that did not
/// answer does.
pub fn start(archive: Arc<Mutex<Opened>>, model: Arc<dyn LocalModel>) {
    std::thread::spawn(move || {
        std::thread::sleep(FIRST_PASS_AFTER);
        loop {
            if passes(&archive, model.as_ref(), PARTIES_OF_A_PASS).is_err() {
                crate::log::problem(
                    "Die Kategorien der Partner ließen sich nicht lesen oder behalten",
                );
            }
            std::thread::sleep(PASS_EVERY);
        }
    });
}

/// Passes one after another until no party waits, the model gives no answer or a pass fails.
fn passes(archive: &Mutex<Opened>, model: &dyn LocalModel, limit: u32) -> rusqlite::Result<()> {
    while let Some(asked) = pass(archive, model, limit)? {
        if asked == 0 {
            break;
        }
    }
    Ok(())
}

/// Asks the model for up to `limit` parties, the archive locked only to read and to keep.
/// Returns how many were asked, `None` when the archive is not open or the model did not answer:
/// they wait for the next pass. An error of the archive ends the pass, and the parties after it
/// wait too.
pub fn pass(
    archive: &Mutex<Opened>,
    model: &dyn LocalModel,
    limit: u32,
) -> rusqlite::Result<Option<usize>> {
    let Some((categories, contexts)) = in_the_archive(archive, |conn| {
        let categories = categories(conn)?;
        let contexts = waiting(conn, limit)?
            .into_iter()
            .map(|party| {
                let context = context_of(conn, party)?;
                let rule = rule_of(
                    conn,
                    party,
                    &context.name,
                    context.incoming > context.outgoing,
                    &categories,
                )?;
                Ok((context, rule))
            })
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((categories, contexts))
    })?
    else {
        return Ok(None);
    };
    for (context, rule) in &contexts {
        let Some(chosen) = choice(model, context, *rule, &categories) else {
            return Ok(None);
        };
        if in_the_archive(archive, |conn| {
            keep(conn, context.party, chosen, Timestamp::now())
        })?
        .is_none()
        {
            return Ok(None);
        }
    }
    Ok(Some(contexts.len()))
}

/// The category for a party: none for a payment service, else the rule's, else the model's.
/// `None` when the model gave no answer: an error, also an unusable reply, is no "keine", and the
/// party waits for the next pass.
fn choice(
    model: &dyn LocalModel,
    context: &Context,
    rule: Option<Option<i64>>,
    categories: &Categories,
) -> Option<Option<i64>> {
    if payment_service(&context.name) {
        return Some(None);
    }
    rule.or_else(|| ask(model, context, categories).ok())
}

/// Runs a step on the open archive. `None` when the archive is not open.
fn in_the_archive<T>(
    archive: &Mutex<Opened>,
    step: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> rusqlite::Result<Option<T>> {
    let guard = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        return Ok(None);
    };
    step(ready.connection()).map(Some)
}

/// The parties to ask: no category, never asked, with at least one booking. The most bookings first, counted without
/// those a statement read again replaced.
pub fn waiting(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT p.id FROM parties p WHERE p.category_id IS NULL AND p.category_asked_at IS NULL AND p.category_by IS NULL
         AND EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL)
         ORDER BY (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL) DESC, p.id LIMIT ?1",
    )?
    .query_map([limit], |row| row.get(0))?
    .collect()
}

/// A category is known by the key it was seeded with, which stays when the owner renames it, else
/// by its name.
pub fn categories(conn: &Connection) -> rusqlite::Result<Vec<(i64, String, String)>> {
    conn.prepare("SELECT id, coalesce(rule_key, name), direction FROM categories ORDER BY direction, position, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect()
}

/// Keeps what the model chose, unless the owner chose meanwhile.
pub fn keep(
    conn: &Connection,
    party: i64,
    category: Option<i64>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE parties SET category_id = coalesce(category_id, ?2),
            category_by = CASE WHEN category_id IS NULL AND ?2 IS NOT NULL THEN 'model' ELSE category_by END,
            category_asked_at = ?3
         WHERE id = ?1 AND (category_by IS NULL OR category_by <> 'owner')",
        params![party, category, now.to_string()],
    )?;
    Ok(())
}

/// A seam of the tests.
#[cfg(test)]
pub fn by_model(conn: &Connection, party: i64) -> rusqlite::Result<bool> {
    use rusqlite::OptionalExtension;
    Ok(conn
        .query_row(
            "SELECT category_by FROM parties WHERE id = ?1",
            [party],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .as_deref()
        == Some("model"))
}

#[cfg(test)]
mod pass_tests;
#[cfg(test)]
mod test_rows;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod waiting_tests;
