//! What the tests of the categories by the model stand up: an archive, its connection, a party
//! with bookings and an answer of the model.

use std::sync::Mutex;

use rusqlite::{Connection, params};

use crate::archive::{self, Opened};
use crate::ollama::ModelError;
pub(super) use crate::parties::{Choice, choose_category};
use crate::testing;

pub(super) fn opened(dir: &std::path::Path) -> Mutex<Opened> {
    Mutex::new(archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap())
}

pub(super) fn with_conn<T>(archive: &Mutex<Opened>, run: impl FnOnce(&Connection) -> T) -> T {
    let guard = archive.lock().unwrap();
    let Opened::Ready(ready) = &*guard else {
        panic!("not ready")
    };
    run(ready.connection())
}

pub(super) fn party_with_bookings(
    conn: &Connection,
    name: &str,
    cents: i64,
    days: &[&str],
    purpose: &str,
) -> i64 {
    let party = crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap();
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    for day in days {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', ?4, ?5)",
            params![account, day, cents, purpose, party],
        )
        .unwrap();
    }
    party
}

pub(super) fn answer(name: &str) -> Result<String, ModelError> {
    Ok(format!(r#"{{"category":"{name}"}}"#))
}
