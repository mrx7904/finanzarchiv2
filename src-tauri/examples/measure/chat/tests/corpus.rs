//! The chat corpus read into an archive, and the check that refuses one read short of its truth.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use finanzarchiv2_lib::archive::{self, Opened};
use finanzarchiv2_lib::pdf;

use crate::chat::corpus::{Tally, end_the_start, months_apart, read_corpus};

fn tally(months: &[(&str, &str, i64, i64)]) -> Tally {
    months
        .iter()
        .map(|(iban, month, count, sum)| (((*iban).into(), (*month).into()), (*count, *sum)))
        .collect()
}

#[test]
fn a_corpus_read_short_of_its_truth_is_refused() {
    let truth = tally(&[
        ("DE00GIRO", "2024-03", 12, -54_321),
        ("DE00GIRO", "2024-04", 10, -12_345),
        ("DE00SPAR", "2024-03", 2, 20_150),
    ]);
    assert_eq!(months_apart(&truth, &truth), 0);
    let short = tally(&[
        ("DE00GIRO", "2024-03", 11, -50_000),
        ("DE00GIRO", "2024-04", 10, -12_345),
    ]);
    assert_eq!(
        months_apart(&truth, &short),
        2,
        "a booking and a month missing"
    );
    let more = tally(&[
        ("DE00GIRO", "2024-03", 12, -54_321),
        ("DE00GIRO", "2024-04", 10, -12_345),
        ("DE00SPAR", "2024-03", 2, 20_150),
        ("DE00SPAR", "2024-05", 1, 100),
    ]);
    assert_eq!(
        months_apart(&truth, &more),
        1,
        "a month the truth does not hold"
    );
}

/// The chat corpus of the repository, invented whole.
pub(super) fn chat_corpus() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/chat")
}

/// The chat corpus read into an archive of its own as the measurement reads it, and the folder the archive lives in.
pub(super) fn archive_of_the_chat_corpus() -> (tempfile::TempDir, PathBuf) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    let opened = archive::open(&path, jiff::Timestamp::now()).unwrap();
    let archive = Arc::new(Mutex::new(opened));
    pdf::init(&[pdf::platform_folder(&root.join("pdfium"))]).unwrap();
    assert!(read_corpus(&archive, &chat_corpus()));
    let guard = archive.lock().unwrap();
    let Opened::Ready(ready) = &*guard else {
        panic!("the archive is not ready")
    };
    assert_eq!(end_the_start(ready.connection(), &chat_corpus()), Ok(()));
    (dir, path)
}

/// The corpus of the chat is read whole, its moves found, its categories pinned and its taxes assigned, so every
/// value reckoned from its truths holds in the archive the chat is asked on.
#[test]
fn the_chat_corpus_is_read_whole_and_holds_its_truth() {
    let corpus = chat_corpus();
    let (_dir, path) = archive_of_the_chat_corpus();
    let conn = finanzarchiv2_lib::chat::read_only(&path).unwrap();
    let conn = &conn;
    let count = |sql: &str| -> i64 { conn.query_row(sql, [], |row| row.get(0)).unwrap() };
    let by_state = count("SELECT count(*) FROM documents WHERE state = 'filed'");
    let pdfs = std::fs::read_dir(corpus.join("kontoauszuege"))
        .unwrap()
        .count()
        / 2
        + std::fs::read_dir(corpus.join("gehalt")).unwrap().count() / 2
        + std::fs::read_dir(corpus.join("rechnungen"))
            .unwrap()
            .count()
            / 2;
    assert_eq!(by_state as usize, pdfs, "every document is filed");
    assert!(count("SELECT count(*) FROM bookings") > 500);
    assert_eq!(
        count("SELECT count(*) FROM booking_pairs WHERE undone_at IS NULL"),
        28
    );
    assert_eq!(count("SELECT count(*) FROM tax_assignments"), 2);
    let payments =
        finanzarchiv2_lib::invoices::payments(conn, jiff::civil::date(2025, 4, 14)).unwrap();
    let states = |wanted: fn(&finanzarchiv2_lib::invoices::Payment) -> bool| {
        payments.values().filter(|payment| wanted(payment)).count()
    };
    use finanzarchiv2_lib::invoices::Payment;
    assert_eq!(
        states(|payment| matches!(payment, Payment::Paid { .. })),
        27
    );
    assert_eq!(states(|payment| matches!(payment, Payment::Open { .. })), 2);
    assert_eq!(
        states(|payment| matches!(payment, Payment::Overdue { .. })),
        1
    );
    let names = |sql: &str| -> std::collections::BTreeSet<String> {
        let mut found = conn.prepare(sql).unwrap();
        found
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    };
    let parties = names("SELECT name FROM parties");
    let named: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(corpus.join("categories.json")).unwrap())
            .unwrap();
    for party in named.keys() {
        assert!(
            parties.contains(party),
            "{party} is no party of the archive: {parties:?}"
        );
    }
    assert_eq!(
        names("SELECT name FROM accounts"),
        ["Girokonto".to_owned(), "Tagesgeld".to_owned()].into()
    );
}
