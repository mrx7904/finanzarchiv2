//! What the measurements open: a copy of the owner's archive, its database read only, the local model.

use std::path::Path;

use finanzarchiv2_lib::archive::{self, Archive, Opened};
use finanzarchiv2_lib::ollama;
use finanzarchiv2_lib::readers;

/// One measurement of a model must end within the GPU budget of 15 minutes (knowledge/decision-model.md). The minute
/// left is for unloading the model and writing the result.
pub const MODEL_BUDGET: std::time::Duration = std::time::Duration::from_secs(14 * 60);
pub const OUT_OF_TIME: &str = "Zeitbudget erreicht";

/// A copy of the archive, migrated as the app opens it. Ends the command when it cannot be opened.
pub fn open_copy(database: &Path) -> Archive {
    let Ok(Opened::Ready(ready)) = archive::open(database, jiff::Timestamp::now()) else {
        eprintln!("Die Kopie des Archivs ließ sich nicht öffnen");
        std::process::exit(1);
    };
    ready
}

pub fn open_read_only(database: &Path) -> rusqlite::Result<rusqlite::Connection> {
    rusqlite::Connection::open_with_flags(database, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
}

/// The model at `OLLAMA_HOST`. Ends the command with the reason when it cannot be reached.
pub fn model_or_exit(model_name: &str) -> ollama::Ollama {
    match ollama::Ollama::from_env(model_name) {
        Ok(model) => model,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

/// The model is unloaded, or the owner is told how to unload it.
pub fn unload(model: &ollama::Ollama, model_name: &str) {
    if model.unload().is_err() {
        eprintln!("Das Modell ließ sich nicht entladen, bitte ollama stop {model_name}");
    }
}

pub fn utc_today() -> jiff::civil::Date {
    jiff::tz::Offset::UTC
        .to_datetime(jiff::Timestamp::now())
        .date()
}

/// What the readers are given for a document of `kind` with its lines, nothing known beside.
pub fn input_of(kind: finanzarchiv2_lib::kinds::Kind, lines: Vec<readers::Line>) -> readers::Input {
    readers::Input {
        kind,
        lines,
        e_invoice: None,
        known: Vec::new(),
        own: Vec::new(),
    }
}

/// The ids of the documents of a database, in their order.
pub fn document_ids(conn: &rusqlite::Connection) -> Vec<i64> {
    conn.prepare("SELECT id FROM documents ORDER BY id")
        .and_then(|mut statement| statement.query_map([], |row| row.get(0))?.collect())
        .unwrap_or_default()
}
