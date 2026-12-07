use super::super::tests::files;
use super::*;
use crate::testing;

#[test]
fn the_jobs_being_read_are_the_open_ones_but_those_waiting_for_the_model() {
    let (_dir, archive) = testing::ready_archive();
    let conn = archive.connection();
    let source = tempfile::tempdir().unwrap();
    enqueue(
        conn,
        &files(source.path(), 5),
        Source::Dialog,
        testing::t0(),
    )
    .unwrap();
    let ids: Vec<i64> = open_jobs(conn).unwrap().iter().map(|job| job.id).collect();
    hold_for_model(conn, ids[0], "Das Modell antwortet nicht.", testing::t0()).unwrap();
    hold_for_model(conn, ids[1], "Das Modell antwortet nicht.", testing::t0()).unwrap();
    fail(conn, ids[2], "Keine lesbare Datei.", testing::t0()).unwrap();
    set_stage(conn, ids[3], Stage::Text, testing::t0()).unwrap();

    let open = count_open(conn).unwrap();
    let waiting_for_model = count_waiting_for_model(conn).unwrap();
    assert_eq!((open, waiting_for_model), (4, 2));
    assert_eq!(count_busy(conn).unwrap(), open - waiting_for_model);
}
