//! The generated corpus read into an archive of its own, as the app reads files handed to it: the intake files every
//! PDF without the model, then the app ends a start as it does: the moves are searched once more, and the parties
//! get their categories. Where the corpus names them (`categories.json`), they are pinned as the owner would, so the
//! values reckoned from its truths hold and no model of the reader is loaded. Else the reader's model gives them, as
//! it does in the background. The chat's model may be another, so every model of the chat is asked on the same
//! archive. A corpus read short of its truth is refused, since its questions would measure the reading.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use finanzarchiv2_lib::archive::{self, Opened};
use finanzarchiv2_lib::taxes::{self, Assignment, On};
use finanzarchiv2_lib::{accounts, categorize, documents, intake, moves, ollama, parties, pdf};
use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension};
use serde_json::Value;

mod truth;

#[cfg(test)]
pub use truth::{Tally, months_apart};

/// How long the intake may take for the corpus, and how often it is asked whether it ended.
const INTAKE_MOST: Duration = Duration::from_secs(300);
const INTAKE_ASKED_EVERY: Duration = Duration::from_millis(200);
/// How long the workers of the intake may take to stop once the corpus is read.
const WORKERS_STOP_WITHIN: Duration = Duration::from_secs(30);
/// The parties one pass of the categories asks, more than the corpus holds.
const PARTIES_PER_PASS: u32 = 200;

/// The archive in `dir`. Ends the command where it cannot be made, the corpus not read or read short of its truth.
pub fn read_into_archive(corpus: &Path, dir: &Path) -> PathBuf {
    let path = dir.join(archive::FILE_NAME);
    let Ok(opened) = archive::open(&path, Timestamp::now()) else {
        eprintln!("Das Archiv für den Korpus ließ sich nicht anlegen");
        std::process::exit(1);
    };
    let archive = Arc::new(Mutex::new(opened));
    if !read_corpus(&archive, corpus) {
        eprintln!(
            "Der Korpus wurde nicht in {} s gelesen",
            INTAKE_MOST.as_secs()
        );
        std::process::exit(1);
    }
    let pinned = json_of(corpus, "categories.json").is_some();
    if !pinned {
        let reader_name = finanzarchiv2_lib::readers::model::default_model();
        let reader = crate::open::model_or_exit(reader_name);
        give_categories(&archive, &reader);
        crate::open::unload(&reader, reader_name);
    }
    let ended = archive
        .lock()
        .map_err(|_| "Das Archiv ist gesperrt".to_owned())
        .and_then(|guard| {
            let Opened::Ready(ready) = &*guard else {
                return Err("Das Archiv ist nicht bereit".to_owned());
            };
            end_the_start(ready.connection(), corpus)
        });
    if let Err(why) = ended {
        eprintln!("{why}");
        std::process::exit(1);
    }
    path
}

/// Whether every PDF of the corpus went through the intake in time.
pub(super) fn read_corpus(archive: &Arc<Mutex<Opened>>, corpus: &Path) -> bool {
    let pdfs: Vec<PathBuf> = documents::expand(&[corpus.to_path_buf()])
        .into_iter()
        .filter(|path| path.extension().is_some_and(|extension| extension == "pdf"))
        .collect();
    let intake = intake::Intake::new(Arc::clone(archive), Box::new(|| {}));
    intake.start(1, pdf::engine().ok());
    if intake.enqueue(&pdfs, documents::Source::Dialog).is_err() {
        return false;
    }
    let started = Instant::now();
    let mut done = false;
    while !done && started.elapsed() < INTAKE_MOST {
        std::thread::sleep(INTAKE_ASKED_EVERY);
        done = crate::timing::import_done(archive);
    }
    // Workers that do not stop in time hold no job any more, the corpus is read.
    let _ = intake.end(WORKERS_STOP_WITHIN);
    done
}

/// The model asked for the category of each party, as the app's background pass does. A pass the model does not
/// answer leaves the parties without one, which the questions of categories then leave out.
fn give_categories(archive: &Mutex<Opened>, model: &ollama::Ollama) {
    while let Ok(Some(asked)) = categorize::pass(archive, model, PARTIES_PER_PASS) {
        if asked == 0 {
            break;
        }
    }
}

/// What the app does once the documents are read and what the corpus names beside them: the moves searched once
/// more, the categories pinned, the accounts named and the tax assignments made, then the check against the truth.
pub fn end_the_start(conn: &Connection, corpus: &Path) -> Result<(), String> {
    let now = Timestamp::now();
    let failed = |_| "Das Archiv des Korpus ließ sich nicht fertig lesen".to_owned();
    moves::find(conn, now).map_err(failed)?;
    let categories: BTreeMap<String, String> = json_of(corpus, "categories.json")
        .and_then(|named| serde_json::from_value(named).ok())
        .unwrap_or_default();
    for (party, category) in &categories {
        pin_category(conn, party, category, now)?;
    }
    for account in json_of(corpus, "accounts.json")
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        name_account(conn, account)?;
    }
    for assigned in json_of(corpus, "taxes.json")
        .as_ref()
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        assign_tax(conn, assigned, now)?;
    }
    check_against_truth(conn, corpus, &categories)
}

fn json_of(corpus: &Path, name: &str) -> Option<Value> {
    let text = std::fs::read_to_string(corpus.join(name)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The party of a name as the app folds it, so a name with its legal form finds the party named without.
fn party_named(conn: &Connection, name: &str) -> Result<i64, String> {
    conn.query_row(
        "SELECT party_id FROM party_aliases WHERE folded = ?1",
        [parties::fold(name)],
        |row| row.get(0),
    )
    .optional()
    .ok()
    .flatten()
    .ok_or_else(|| format!("Den Zahlungspartner {name} gibt es im Archiv nicht"))
}

fn pin_category(
    conn: &Connection,
    party: &str,
    category: &str,
    now: Timestamp,
) -> Result<(), String> {
    let Ok(party) = party_named(conn, party) else {
        // A sender of an invoice the intake left in "Prüfen" has no party, and no booking to count.
        return Ok(());
    };
    let id: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE name = ?1",
            [category],
            |row| row.get(0),
        )
        .map_err(|_| format!("Die Kategorie {category} gibt es nicht"))?;
    parties::overview::set_category(conn, party, Some(id), now)
        .map_err(|_| format!("Die Kategorie von {party} ließ sich nicht setzen"))
}

fn name_account(conn: &Connection, account: &Value) -> Result<(), String> {
    let iban = account["iban"]
        .as_str()
        .unwrap_or_default()
        .replace(' ', "");
    let name = account["name"].as_str().unwrap_or_default();
    let id: i64 = conn
        .query_row(
            "SELECT id FROM accounts WHERE replace(iban, ' ', '') = ?1",
            [&iban],
            |row| row.get(0),
        )
        .map_err(|_| format!("Das Konto {name} wurde nicht gelesen"))?;
    accounts::rename(conn, id, name).map_err(|error| error.to_string())
}

/// The tax assignment of `assigned` on its booking, found by day, amount and party.
fn assign_tax(conn: &Connection, assigned: &Value, now: Timestamp) -> Result<(), String> {
    let party = party_named(conn, assigned["party"].as_str().unwrap_or_default())?;
    let booking: i64 = conn
        .query_row(
            "SELECT id FROM bookings WHERE day = ?1 AND amount_cents = ?2 AND party_id = ?3 AND replaced_by IS NULL",
            rusqlite::params![
                assigned["day"].as_str().unwrap_or_default(),
                assigned["cents"].as_i64().unwrap_or_default(),
                party
            ],
            |row| row.get(0),
        )
        .map_err(|_| "Die Buchung einer Steuerzuordnung wurde nicht gelesen".to_owned())?;
    let assignment = Assignment {
        category: assigned["category"].as_str().unwrap_or_default().to_owned(),
        share_percent: assigned["share_percent"].as_i64().unwrap_or(100),
        refunded_cents: 0,
        labour_cents: assigned["labour_cents"].as_i64(),
    };
    taxes::assign(conn, On::Booking(booking), &assignment, now).map_err(|error| error.to_string())
}

/// Per account and month the bookings of the archive against the truths, and where the categories are pinned, what
/// the evaluations count against what the truths give.
fn check_against_truth(
    conn: &Connection,
    corpus: &Path,
    categories: &BTreeMap<String, String>,
) -> Result<(), String> {
    let failed = |_| "Das Archiv des Korpus ließ sich nicht lesen".to_owned();
    let printed = truth::printed(corpus);
    let apart = truth::months_apart(
        &truth::tally_of_truths(&printed),
        &truth::tally_of_archive(conn).map_err(failed)?,
    );
    if apart > 0 {
        return Err(format!(
            "Der Korpus wurde nicht vollständig gelesen: {apart} Monate weichen ab"
        ));
    }
    if categories.is_empty() {
        return Ok(());
    }
    let directions: BTreeMap<String, String> = conn
        .prepare("SELECT name, direction FROM categories")
        .and_then(|mut names| {
            names
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })
        .map_err(failed)?;
    let apart = truth::categories_apart(
        &truth::counted_of_truths(&printed, categories, &directions),
        &truth::counted_of_archive(conn).map_err(failed)?,
    );
    if apart > 0 {
        return Err(format!(
            "Die Auswertungen des Korpus weichen in {apart} Kategorien eines Jahres von seiner Wahrheit ab"
        ));
    }
    Ok(())
}

/// The day the corpus was made for, as its `corpus.json` names it, so its questions are asked on that day in any
/// year. `None` for a corpus without one.
pub fn day_of(corpus: &Path) -> Option<jiff::civil::Date> {
    json_of(corpus, "corpus.json")?["today"]
        .as_str()?
        .parse()
        .ok()
}
