//! The checks on a copy of the owner's archive (the database with its folder `Archiv` beside it): every document
//! goes through the stages `read` to `checked` with the model, and how many are filed and why the others wait is
//! counted.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;

use finanzarchiv2_lib::archive::Opened;
use finanzarchiv2_lib::pdf::Pdfium;
use finanzarchiv2_lib::{checks, documents, intake, ollama, readers};
use serde_json::json;

use crate::open::{MODEL_BUDGET, OUT_OF_TIME, model_or_exit, open_copy, unload};
use crate::tally::{Tallies, Tally, count, report, write};

/// A check that failed for documents of a kind, on a field or on the whole document.
struct Waiting {
    kind: String,
    check: String,
    field: Option<String>,
    documents: i64,
}

pub fn measure_checks(pdfium: &Pdfium, model_name: &str, database: &Path, out: &Path) {
    let model = model_or_exit(model_name);
    let opened = open_copy(database);
    queue_again(
        opened.connection(),
        &documents::archive_root(database),
        pdfium,
    );
    let archive = Mutex::new(Opened::Ready(opened));
    let started = std::time::Instant::now();
    let stopped = run_jobs(&archive, pdfium, &model, started);
    unload(&model, model_name);
    let mut tallies = Tallies::new();
    if let Ok(guard) = archive.lock()
        && let Opened::Ready(ready) = &*guard
    {
        tallies = filed_and_waiting(ready.connection());
    }
    let mut result = report("archive", &tallies);
    result["reader"] = json!("checks");
    result["model"] = json!(model_name);
    result["seconds"] = json!(started.elapsed().as_secs());
    result["stopped"] = json!(stopped);
    println!("  {} s", started.elapsed().as_secs());
    if let Some(reason) = &stopped {
        eprintln!("Abgebrochen: {reason}");
    }
    write(&out.join("private").join("archive-checks.json"), &result);
}

/// The steps the app takes at its start, so every document of the copy waits for its stages again. A step that fails
/// leaves the copy as it was, and the counts show it.
fn queue_again(conn: &rusqlite::Connection, root: &Path, pdfium: &Pdfium) {
    let now = jiff::Timestamp::now();
    let _ = documents::classify_missing(conn);
    let _ = readers::e_invoice::extract_missing(conn, root, pdfium);
    let _ = readers::read_outdated(conn, now);
    let _ = checks::supersede_statement_rule(conn, now);
    let _ = checks::requeue_unchecked(conn, root, now);
}

/// Runs the open jobs of the intake one after the other until none is left, the budget is spent or the model or the
/// copy fails. Gives back why it stopped early.
fn run_jobs(
    archive: &Mutex<Opened>,
    pdfium: &Pdfium,
    model: &ollama::Ollama,
    started: std::time::Instant,
) -> Option<String> {
    let paused = AtomicBool::new(false);
    loop {
        if started.elapsed() > MODEL_BUDGET {
            return Some(OUT_OF_TIME.to_owned());
        }
        let job = archive.lock().ok().and_then(|guard| match &*guard {
            Opened::Ready(ready) => intake::jobs::open_jobs(ready.connection())
                .ok()?
                .into_iter()
                .next(),
            _ => None,
        });
        let job = job?;
        match intake::process(
            archive,
            Some(pdfium),
            Some(model),
            &job,
            &paused,
            &mut |_| false,
        ) {
            Ok(intake::Stage::Model) => return Some("Das Modell antwortet nicht".to_owned()),
            Ok(_) => {}
            Err(_) => return Some("Die Kopie ließ sich nicht schreiben".to_owned()),
        }
    }
}

/// How many documents of each kind are filed, and how many wait for each check.
fn filed_and_waiting(conn: &rusqlite::Connection) -> Tallies {
    let mut tallies = Tallies::new();
    let states: Vec<(String, String)> = conn
        .prepare("SELECT kind, state FROM documents")
        .and_then(|mut statement| {
            statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
                .collect()
        })
        .unwrap_or_default();
    for (kind, state) in states {
        count(&mut tallies, format!("{kind}.filed"), state == "filed");
    }
    for waiting in waiting_by_check(conn) {
        let key = format!(
            "{}.waits for {}{}",
            waiting.kind,
            waiting.check,
            waiting
                .field
                .map(|field| format!(" {field}"))
                .unwrap_or_default()
        );
        let documents = u32::try_from(waiting.documents).unwrap_or(0);
        tallies.insert(
            key,
            Tally {
                right: documents,
                total: documents,
            },
        );
    }
    tallies
}

fn waiting_by_check(conn: &rusqlite::Connection) -> Vec<Waiting> {
    conn.prepare(
        "SELECT d.kind, c.check_id, c.field, count(*) FROM field_checks c JOIN documents d ON d.id = c.document_id
                 WHERE c.passed = 0 AND c.check_id LIKE 'check:%' GROUP BY 1, 2, 3",
    )
    .and_then(|mut statement| {
        statement
            .query_map([], |row| {
                Ok(Waiting {
                    kind: row.get(0)?,
                    check: row.get(1)?,
                    field: row.get(2)?,
                    documents: row.get(3)?,
                })
            })?
            .collect()
    })
    .unwrap_or_default()
}
