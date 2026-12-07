//! A pass that cannot read the archive or keep what it chose fails, and is no model that did not
//! answer: the passes pause until the next time and ask no party again at once.

use super::test_rows::{answer, opened, party_with_bookings, with_conn};
use super::*;
use crate::readers::model::tests::Scripted;

/// Every change of a party is refused, so no category can be kept.
const REFUSE_EVERY_CHANGE_OF_A_PARTY: &str = "CREATE TEMP TRIGGER refused BEFORE UPDATE ON parties BEGIN SELECT RAISE(ABORT, 'refused'); END";

/// A table of the connection that hides the categories of the archive, so they cannot be read.
const HIDE_THE_CATEGORIES: &str = "CREATE TEMP TABLE categories (id INTEGER)";

#[test]
fn a_category_that_cannot_be_kept_ends_the_pass_as_a_failure() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
        party_with_bookings(conn, "Max Muster", -5_000, &["2026-01-07"], "Danke");
        conn.execute_batch(REFUSE_EVERY_CHANGE_OF_A_PARTY).unwrap();
    });
    let model = Scripted::new(vec![answer("Abos und Medien"), answer("keine")]);

    assert!(pass(&archive, &model, 40).is_err());
    assert_eq!(
        model.prompts.lock().unwrap().len(),
        1,
        "the pass ends at the first party it cannot keep"
    );
}

#[test]
fn a_pass_that_cannot_read_the_archive_fails() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
        conn.execute_batch(HIDE_THE_CATEGORIES).unwrap();
    });
    let model = Scripted::new(vec![answer("Abos und Medien")]);

    assert!(pass(&archive, &model, 40).is_err());
    assert!(model.prompts.lock().unwrap().is_empty());
}

#[test]
fn the_passes_stop_at_a_category_that_cannot_be_kept_and_ask_no_party_twice() {
    let dir = tempfile::tempdir().unwrap();
    let archive = opened(dir.path());
    with_conn(&archive, |conn| {
        party_with_bookings(conn, "Beispiel Musik AB", -999, &["2026-01-05"], "Abo");
        conn.execute_batch(REFUSE_EVERY_CHANGE_OF_A_PARTY).unwrap();
    });
    let model = Scripted::new(vec![answer("Abos und Medien"); 3]);

    assert!(passes(&archive, &model, 40).is_err());
    assert_eq!(model.prompts.lock().unwrap().len(), 1);
}
