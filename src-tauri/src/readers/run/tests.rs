use super::*;
use crate::archive::{self, Opened};

#[test]
fn a_question_whether_a_document_is_a_mail_that_fails_is_an_error_not_no() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(archive::FILE_NAME);
    let Opened::Ready(ready) = archive::open(&path, crate::testing::t0()).unwrap() else {
        panic!("not ready")
    };
    let conn = ready.connection();
    conn.execute_batch("ALTER TABLE documents RENAME COLUMN file_type TO file_kind")
        .unwrap();
    let input = Input {
        kind: Kind::Invoice,
        lines: Vec::new(),
        e_invoice: None,
        known: Vec::new(),
        own: Vec::new(),
    };
    assert!(readers_of(conn, 1, &input).is_err());
}
