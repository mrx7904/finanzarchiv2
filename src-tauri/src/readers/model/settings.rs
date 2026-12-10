//! Which model reads: the default of this computer, the owner's choice and "Ohne Modell lesen".

use rusqlite::OptionalExtension;

pub const MODEL_SETTING: &str = "model.name";
/// The model that reads when the owner chose none on a computer with `LARGE_MEMORY_BYTES` or more
/// (knowledge/decision-model.md).
pub const LARGE_MODEL: &str = "gemma4:12b-it-qat";
/// The model below that.
pub const SMALL_MODEL: &str = "gemma4:e2b-it-qat";
/// From this memory in all the larger model fits beside the system and the app. A computer of 16 GB reports a little
/// less than 16, so the line lies at 14.
pub const LARGE_MEMORY_BYTES: u64 = 14 * 1024 * 1024 * 1024;

/// A memory that cannot be read takes the smaller model.
pub fn default_for(memory: Option<u64>) -> &'static str {
    if memory.is_some_and(|bytes| bytes >= LARGE_MEMORY_BYTES) {
        LARGE_MODEL
    } else {
        SMALL_MODEL
    }
}

/// The default of this computer, its memory read once. A model the owner chose always counts over it.
pub fn default_model() -> &'static str {
    static DEFAULT: std::sync::OnceLock<&'static str> = std::sync::OnceLock::new();
    DEFAULT.get_or_init(|| {
        let memory = sysinfo::System::new_with_specifics(
            sysinfo::RefreshKind::nothing()
                .with_memory(sysinfo::MemoryRefreshKind::nothing().with_ram()),
        )
        .ok()
        .map(|system| system.total_memory())
        .filter(|bytes| *bytes > 0);
        default_for(memory)
    })
}

/// The model the owner chose, the default of this computer where the owner chose none.
pub fn configured(conn: &rusqlite::Connection) -> rusqlite::Result<String> {
    Ok(setting(conn, MODEL_SETTING)?
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| default_model().to_owned()))
}

/// The value of a setting, `None` where it is not there.
fn setting(conn: &rusqlite::Connection, key: &str) -> rusqlite::Result<Option<String>> {
    conn.query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
        row.get::<_, String>(0)
    })
    .optional()
}

/// The owner's choice of the model, empty for the default. Kept in the archive, so it holds over a restart.
pub fn choose(conn: &rusqlite::Connection, name: &str) -> rusqlite::Result<()> {
    let name = name.trim();
    if name.is_empty() || name == default_model() {
        conn.execute("DELETE FROM settings WHERE key = ?1", [MODEL_SETTING])?;
    } else {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [MODEL_SETTING, name],
        )?;
    }
    Ok(())
}

/// The model of the chat, apart from the one that reads (knowledge/decision-model.md, "The model of the chat").
pub const CHAT_MODEL_SETTING: &str = "chat.model";

/// The model the owner chose for the chat, the model that reads where the owner chose none. A query that fails is an
/// error and never the reader's model.
pub fn chat_configured(conn: &rusqlite::Connection) -> rusqlite::Result<String> {
    match chat_own(conn)? {
        Some(name) => Ok(name),
        None => configured(conn),
    }
}

/// The model the owner chose for the chat, none while the chat follows the one that reads.
pub fn chat_own(conn: &rusqlite::Connection) -> rusqlite::Result<Option<String>> {
    Ok(setting(conn, CHAT_MODEL_SETTING)?.filter(|name| !name.trim().is_empty()))
}

/// The owner's choice of the chat's model, empty to follow the model that reads again.
pub fn choose_chat(conn: &rusqlite::Connection, name: &str) -> rusqlite::Result<()> {
    let name = name.trim();
    if name.is_empty() {
        conn.execute("DELETE FROM settings WHERE key = ?1", [CHAT_MODEL_SETTING])?;
    } else {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [CHAT_MODEL_SETTING, name],
        )?;
    }
    Ok(())
}

/// "Ohne Modell lesen", off until the owner switches it on.
pub const WITHOUT_SETTING: &str = "intake.without_model";

pub fn without_model(conn: &rusqlite::Connection) -> rusqlite::Result<bool> {
    Ok(setting(conn, WITHOUT_SETTING)?.as_deref() == Some("1"))
}

pub fn set_without_model(conn: &rusqlite::Connection, on: bool) -> rusqlite::Result<()> {
    if on {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [WITHOUT_SETTING],
        )?;
    } else {
        conn.execute("DELETE FROM settings WHERE key = ?1", [WITHOUT_SETTING])?;
    }
    Ok(())
}
