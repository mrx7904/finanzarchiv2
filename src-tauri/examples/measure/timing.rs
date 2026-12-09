//! How quick the app is on a copy of the owner's archive: the commands the views call at start, a page image, the
//! list of Dokumente, an import beside them, and the timing lines of the app's log. Times and counts only.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use finanzarchiv2_lib::archive::{self, Opened};
use finanzarchiv2_lib::commands::{self as c, money::BookingFilter};
use finanzarchiv2_lib::invoices::PaymentState;
use finanzarchiv2_lib::{evaluations, invoices, measured, search};
use serde_json::{Value, json};

use crate::open::{open_copy, open_read_only, utc_today};
use crate::tally::{is_pdf, write};

/// The widths of a page at 100 % and at 200 % of a wide column, in pixels.
const PAGE_WIDTHS: [(&str, u32); 2] = [("100 %", 1280), ("200 %", 2560)];
/// A list is timed as the best of so many runs, a command as the best of `COMMAND_RUNS`.
const LIST_RUNS: usize = 5;
const COMMAND_RUNS: usize = 3;
/// The rows of bookings a view asks for at once.
const BOOKINGS_PAGE: u32 = 200;
/// The days of the line of time of Start before and after today: 112 days with today.
const DAYS_BACK: u32 = 45;
const DAYS_AHEAD: u32 = 66;
/// How long an import is watched at most, how often the lock and the list are probed, and every how many probes the
/// end of the import is asked.
const IMPORT_MOST: Duration = Duration::from_secs(1200);
const PROBE_EVERY: Duration = Duration::from_millis(25);
const PROBES_PER_ASK: u32 = 20;

/// How long the first page of the largest document of the archive takes, rendered at each width without the cache.
pub fn measure_page_timing(
    pdfium: &pdfium_render::prelude::Pdfium,
    database: &Path,
    files: Option<&Path>,
    out: &Path,
) {
    let ready = open_copy(database);
    let largest: Option<(i64, i64)> = ready
        .connection()
        .query_row("SELECT id, pages FROM documents WHERE file_type = 'pdf' AND pages IS NOT NULL ORDER BY pages DESC, size_bytes DESC LIMIT 1", [], |row| Ok((row.get(0)?, row.get(1)?)))
        .ok();
    let Some((document, pages)) = largest else {
        eprintln!("Kein PDF im Archiv");
        std::process::exit(1);
    };
    // The originals lie beside the real archive; a copy of the database has none, so `--files` names their folder.
    let root = files.map_or_else(
        || finanzarchiv2_lib::documents::archive_root(ready.path()),
        Path::to_path_buf,
    );
    let Ok(Some((original, file_type))) =
        finanzarchiv2_lib::documents::stored_of(ready.connection(), &root, document)
    else {
        eprintln!("Die Datei fehlt");
        std::process::exit(1);
    };
    let mut timings = BTreeMap::new();
    for (zoom, width) in PAGE_WIDTHS {
        let cache = tempfile::tempdir().unwrap_or_else(|_| std::process::exit(1));
        let started = Instant::now();
        let asked = finanzarchiv2_lib::previews::AskedPage {
            original: &original,
            page: 1,
            width,
        };
        let rendered =
            finanzarchiv2_lib::previews::page_png(cache.path(), asked, file_type, Some(pdfium));
        let ms = rendered
            .is_ok()
            .then(|| started.elapsed().as_secs_f64() * 1000.0);
        match ms {
            Some(ms) => println!("  {zoom}: {width} px in {ms:.0} ms"),
            None => println!("  {zoom}: {width} px nicht gerendert"),
        }
        timings.insert(zoom, ms);
    }
    println!("  größtes Dokument: {pages} Seiten");
    write(
        &out.join("private").join("page-timing.json"),
        &json!({ "reader": "page-timing", "pages": pages, "milliseconds": timings }),
    );
}

/// How quick the list of Dokumente stands: the documents and the time of the rows the window gets.
pub fn measure_documents_list(database: &Path, out: &Path) {
    let ready = open_copy(database);
    let runs: Option<Vec<(usize, f64)>> = (0..LIST_RUNS)
        .map(|_| {
            let started = Instant::now();
            let rows = c::documents::document_rows(ready.connection()).ok()?;
            Some((rows.len(), started.elapsed().as_secs_f64() * 1000.0))
        })
        .collect();
    let documents = runs
        .as_ref()
        .and_then(|runs| runs.last())
        .map(|(count, _)| *count);
    let best = runs.map(|runs| runs.iter().map(|(_, ms)| *ms).fold(f64::MAX, f64::min));
    match (documents, best) {
        (Some(documents), Some(best)) => println!("  {documents} Dokumente in {best:.1} ms"),
        _ => println!("  Die Liste ließ sich nicht lesen"),
    }
    write(
        &out.join("private").join("documents-list.json"),
        &json!({ "reader": "documents-list", "documents": documents, "milliseconds": best }),
    );
}

/// The time each command takes that the views call at start, on the reading connection of the window, and with
/// `files` the longest wait for the lock of the archive and for a list while `count` copies of them are imported.
pub fn measure_commands(database: &Path, files: Option<&Path>, count: usize, out: &Path) {
    let Ok(opened) = archive::open(database, jiff::Timestamp::now()) else {
        eprintln!("Die Kopie des Archivs ließ sich nicht öffnen");
        std::process::exit(1);
    };
    let Ok(reader) = archive::open_reader(database) else {
        eprintln!("Die lesende Verbindung ließ sich nicht öffnen");
        std::process::exit(1);
    };
    let filter = first_bookings();
    let times = command_times(&reader, &filter, &opened);
    for (name, ms) in &times {
        match ms {
            Some(ms) => println!("  {name}: {ms:.1} ms"),
            None => println!("  {name}: Fehler"),
        }
    }
    let rows = |sql: &str| reader.query_row(sql, [], |row| row.get::<_, i64>(0)).ok();
    let sizes = json!({
        "documents": rows("SELECT count(*) FROM documents"),
        "lines": rows("SELECT count(*) FROM page_lines"),
        "bookings": rows("SELECT count(*) FROM bookings"),
    });
    println!("  {sizes}");
    let invoices = invoice_counts(&reader, &filter);
    println!("  {invoices}");
    let mut result = json!({ "commands_ms": times, "sizes": sizes, "invoices": invoices });
    if let Some(folder) = files {
        result["import"] = import_while_listing(folder, count, opened, &reader);
    }
    write(&out.join("private").join("commands.json"), &result);
}

/// The first page of every booking, as "Umsätze" asks for it.
fn first_bookings() -> BookingFilter {
    BookingFilter {
        account: None,
        from: None,
        to: None,
        category: None,
        text: None,
        offset: 0,
        limit: BOOKINGS_PAGE,
        around: None,
        direction: None,
        without_category: None,
        party: None,
        bookings: None,
        document: None,
        except_categories: None,
    }
}

/// The best of three runs of `run` in milliseconds, none when a run failed.
fn best_time(run: &dyn Fn() -> bool) -> Option<f64> {
    let mut best = f64::MAX;
    for _ in 0..COMMAND_RUNS {
        let started = Instant::now();
        if !run() {
            return None;
        }
        best = best.min(started.elapsed().as_secs_f64() * 1000.0);
    }
    Some(best)
}

fn command_times(
    reader: &rusqlite::Connection,
    filter: &BookingFilter,
    opened: &Opened,
) -> BTreeMap<&'static str, Option<f64>> {
    let year = first_year(reader);
    let mut times = BTreeMap::new();
    times.insert(
        "list_documents",
        best_time(&|| c::documents::document_rows(reader).is_ok()),
    );
    times.insert(
        "filed_summary",
        best_time(&|| c::documents::filed_of(reader, "").is_ok()),
    );
    times.insert(
        "list_bookings",
        best_time(&|| c::money::bookings_page(reader, filter).is_ok()),
    );
    times.insert(
        "review_groups",
        best_time(&|| finanzarchiv2_lib::review::groups(reader).is_ok()),
    );
    times.insert(
        "list_accounts",
        best_time(&|| {
            finanzarchiv2_lib::accounts::list(reader, jiff::civil::date(9999, 12, 31)).is_ok()
        }),
    );
    times.insert(
        "balances_by_month",
        best_time(&|| c::balances::balances_row(reader).is_ok()),
    );
    times.insert(
        "evaluation_year",
        best_time(&|| {
            evaluations::Period::year(year)
                .is_some_and(|whole| c::evaluations::period_row(reader, whole).is_ok())
        }),
    );
    times.insert(
        "start_days",
        best_time(&|| c::days::start_days_row(reader, utc_today(), DAYS_BACK, DAYS_AHEAD).is_ok()),
    );
    times.insert(
        "evaluation_steps",
        best_time(&|| {
            evaluations::Period::year(year)
                .is_some_and(|whole| c::evaluations::steps_row(reader, whole, utc_today()).is_ok())
        }),
    );
    times.insert(
        "tax_year",
        best_time(&|| c::taxes::year_row(reader, year).is_ok()),
    );
    times.extend(search_times(reader, opened));
    times
}

/// The first year of the evaluations, 2026 for an archive without one.
fn first_year(reader: &rusqlite::Connection) -> i32 {
    evaluations::years(reader)
        .ok()
        .and_then(|years| years.first().copied())
        .unwrap_or(2026)
}

fn search_times(
    reader: &rusqlite::Connection,
    opened: &Opened,
) -> BTreeMap<&'static str, Option<f64>> {
    let mut times = BTreeMap::new();
    // Words and an amount any archive holds, never a value of this one.
    for (query, name) in [
        ("Rechnung", "search_documents Rechnung"),
        ("Rechnung 2025", "search_documents Rechnung 2025"),
        ("100", "search_documents 100"),
    ] {
        times.insert(
            name,
            best_time(&|| search::documents(reader, query, search::MAX_DOCUMENTS).is_ok()),
        );
    }
    // The quick search reads the folded texts, which are kept once on the writing connection of the copy.
    if let Opened::Ready(ready) = opened {
        let _ = search::quick::fill(ready.connection());
    }
    for (query, name) in [
        ("Rechnung", "quick_search Rechnung"),
        ("34,12", "quick_search 34,12"),
        ("xyz-nichts", "quick_search xyz-nichts"),
    ] {
        times.insert(
            name,
            best_time(&|| search::quick::search(reader, query).is_ok()),
        );
    }
    times
}

/// How many invoices are paid, open, overdue or no longer expected, and the spendings without a document.
fn invoice_counts(reader: &rusqlite::Connection, filter: &BookingFilter) -> Value {
    let today = utc_today();
    let payments = invoices::payments(reader, today).ok();
    let of = |state: Option<PaymentState>| {
        payments.as_ref().map(|payments| {
            payments
                .values()
                .filter(|payment| payment.state() == state)
                .count()
        })
    };
    let without = c::money::bookings_page(
        reader,
        &BookingFilter {
            document: Some("without".into()),
            ..filter.clone()
        },
    )
    .ok()
    .map(|page| page.total);
    json!({
        "paid": of(Some(PaymentState::Paid)),
        "open": of(Some(PaymentState::Open)),
        "overdue": of(Some(PaymentState::Overdue)),
        "not_expected": of(None),
        "spendings_without_document": without,
        "payments_ms": best_time(&|| invoices::payments(reader, today).is_ok()),
    })
}

/// `count` copies of the PDFs of `folder` imported, while the lock of the archive and the list of Dokumente on the
/// reading connection are timed again and again.
fn import_while_listing(
    folder: &Path,
    count: usize,
    opened: Opened,
    reader: &rusqlite::Connection,
) -> Value {
    let found = pdfs_in(folder);
    let copies = tempfile::tempdir().unwrap_or_else(|_| std::process::exit(1));
    let paths = copies_of(&found, count, copies.path());
    let archive = Arc::new(Mutex::new(opened));
    let intake = finanzarchiv2_lib::intake::Intake::new(Arc::clone(&archive), Box::new(|| {}));
    intake.start(2, finanzarchiv2_lib::pdf::engine().ok());
    let started = Instant::now();
    // A file that cannot be queued is no part of the import, which the count of files below shows.
    let _ = intake.enqueue(&paths, finanzarchiv2_lib::documents::Source::Dialog);
    let (mut lock_wait, mut list_time, mut probes, mut lists_failed) =
        (0.0_f64, 0.0_f64, 0_u32, 0_u32);
    let mut finished = false;
    while started.elapsed() < IMPORT_MOST {
        let waited = Instant::now();
        drop(archive.lock());
        lock_wait = lock_wait.max(waited.elapsed().as_secs_f64() * 1000.0);
        let listed = Instant::now();
        if c::documents::document_rows(reader).is_ok() {
            list_time = list_time.max(listed.elapsed().as_secs_f64() * 1000.0);
        } else {
            lists_failed += 1;
        }
        probes += 1;
        if probes % PROBES_PER_ASK == 0 && import_done(&archive) {
            finished = true;
            break;
        }
        std::thread::sleep(PROBE_EVERY);
    }
    let seconds = started.elapsed().as_secs_f64();
    let ended = if finished {
        "beendet".to_owned()
    } else {
        format!(
            "nach {} s abgebrochen, der Import lief noch",
            IMPORT_MOST.as_secs()
        )
    };
    println!(
        "  Import von {} Dateien {ended} in {seconds:.0} s: längstes Warten auf die Sperre {lock_wait:.1} ms, längste Liste auf der lesenden Verbindung {list_time:.1} ms, {lists_failed} Listen nicht gelesen, {probes} Proben",
        paths.len()
    );
    json!({ "files": paths.len(), "finished": finished, "seconds": seconds.round(), "lock_wait_ms": lock_wait, "list_ms_while_importing": list_time, "lists_failed": lists_failed, "probes": probes })
}

fn pdfs_in(folder: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .filter_map(|entry| entry.ok().map(|entry| entry.path()))
                .filter(|path| is_pdf(path))
                .collect()
        })
        .unwrap_or_default();
    found.sort();
    if found.is_empty() {
        eprintln!("Keine PDFs in {}", folder.display());
        std::process::exit(1);
    }
    found
}

/// `count` copies of the PDFs in turn, each differing in a comment after the end of the file, so none is a double.
fn copies_of(found: &[PathBuf], count: usize, dir: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    for at in 0..count {
        let source = &found[at % found.len()];
        let mut bytes = fs::read(source).unwrap_or_default();
        bytes.extend_from_slice(format!("\n%measure {at}\n").as_bytes());
        let path = dir.join(format!("datei-{at:04}.pdf"));
        if fs::write(&path, bytes).is_ok() {
            paths.push(path);
        }
    }
    paths
}

/// Whether the intake has no job left that runs: each is filed, waits in "Prüfen" or failed. An archive that cannot
/// be read has none.
pub fn import_done(archive: &Mutex<Opened>) -> bool {
    let Ok(guard) = archive.lock() else {
        return true;
    };
    let Opened::Ready(ready) = &*guard else {
        return true;
    };
    ready
        .connection()
        .query_row(
            "SELECT count(*) FROM intake_jobs WHERE stage NOT IN ('filed', 'waiting', 'failed')",
            [],
            |row| row.get::<_, i64>(0),
        )
        .map_or(true, |open| open == 0)
}

/// The timing lines of the app's log, summed. The older file the log was moved aside to is read first.
pub fn measure_timing(log: &Path, out: &Path) {
    let older = fs::read_to_string(log.with_extension("log.1")).unwrap_or_default();
    let Ok(newer) = fs::read_to_string(log) else {
        eprintln!("Das Protokoll ließ sich nicht lesen");
        std::process::exit(1);
    };
    let summary = measured::summarize(older.lines().chain(newer.lines()));
    let result = measured::to_json(&summary);
    println!(
        "{}",
        serde_json::to_string_pretty(&result).unwrap_or_default()
    );
    write(&out.join("private").join("mail-timing.json"), &result);
}

/// The documents that wait in "Prüfen" in a copy of the archive, by reason and source.
pub fn measure_waiting(database: &Path, out: &Path) {
    let counts = open_read_only(database).and_then(|conn| measured::waiting(&conn));
    let Ok(counts) = counts else {
        eprintln!("Die Kopie der Datenbank ließ sich nicht lesen");
        std::process::exit(1);
    };
    let result = measured::waiting_json(&counts);
    println!(
        "{}",
        serde_json::to_string_pretty(&result).unwrap_or_default()
    );
    write(&out.join("private").join("review-waiting.json"), &result);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_that_failed_has_no_time() {
        assert_eq!(best_time(&|| false), None);
        assert!(best_time(&|| true).is_some_and(|ms| ms >= 0.0));
    }
}
