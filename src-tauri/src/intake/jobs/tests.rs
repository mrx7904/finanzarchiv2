use super::super::tests::{files, open};
use super::*;
use crate::testing;

fn with_ready<T>(
    archive: &std::sync::Mutex<crate::archive::Opened>,
    read: impl FnOnce(&Connection) -> T,
) -> T {
    let guard = crate::archive::lock(archive);
    let crate::archive::Opened::Ready(ready) = &*guard else {
        panic!("not ready")
    };
    read(ready.connection())
}

#[test]
fn the_jobs_being_read_are_the_open_ones_but_those_waiting_for_the_model() {
    let dir = tempfile::tempdir().unwrap();
    let archive = open(&dir.path().join(crate::archive::FILE_NAME));
    let source = tempfile::tempdir().unwrap();
    let paths = files(source.path(), 5);
    let ids: Vec<i64> = with_ready(&archive, |conn| {
        enqueue(conn, &paths, Source::Dialog, testing::t0()).unwrap();
        open_jobs(conn).unwrap().iter().map(|job| job.id).collect()
    });
    with_ready(&archive, |conn| {
        hold_for_model(conn, ids[0], "Das Modell antwortet nicht.", testing::t0()).unwrap();
        hold_for_model(conn, ids[1], "Das Modell antwortet nicht.", testing::t0()).unwrap();
        fail(conn, ids[2], "Keine lesbare Datei.", testing::t0()).unwrap();
        set_stage(conn, ids[3], Stage::Text, testing::t0()).unwrap();
    });

    let (open, waiting_for_model, reading) = with_ready(&archive, |conn| {
        (
            count_open(conn).unwrap(),
            count_waiting_for_model(conn).unwrap(),
            count_busy(conn).unwrap(),
        )
    });
    assert_eq!((open, waiting_for_model), (4, 2));
    assert_eq!(reading, open - waiting_for_model);
}
