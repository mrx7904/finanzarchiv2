//! The archive fills while the window is closed (`knowledge/decision-background.md`): two switches of the owner,
//! both off at the start. "Mit dem Computer starten" lets the system start the app without a window
//! (`tauri-plugin-autostart`, with `START_HIDDEN` among its arguments). "Beim Schließen weiterlaufen" keeps the app
//! with its intake, watcher and mail reader when the window is closed, with an icon in the tray (the menu bar of the
//! Mac) that opens it again, pauses the intake and ends the app, and says how many documents wait in "Prüfen". No
//! notification of the system is ever shown (`spec/concept.md`).

use rusqlite::{Connection, OptionalExtension};

/// The setting of "Beim Schließen weiterlaufen". Its row is there, with `ON`, only while it is on.
pub const KEEP_RUNNING: &str = "background.keep_running";
const ON: &str = "1";
/// The argument the system starts the app with when it starts with the computer: no window, only the tray.
pub const START_HIDDEN: &str = "--im-hintergrund";
pub const TRAY: &str = "finanzarchiv";

pub fn keep_running(conn: &Connection) -> rusqlite::Result<bool> {
    let stored = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [KEEP_RUNNING],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(stored.is_some_and(|value| value == ON))
}

pub fn set_keep_running(conn: &Connection, on: bool) -> rusqlite::Result<()> {
    if on {
        conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            [KEEP_RUNNING, ON],
        )?;
    } else {
        conn.execute("DELETE FROM settings WHERE key = ?1", [KEEP_RUNNING])?;
    }
    Ok(())
}

pub fn started_hidden(args: &[String]) -> bool {
    args.iter().any(|arg| arg == START_HIDDEN)
}

/// The tooltip of the icon in the tray.
pub fn tray_words(waiting: u32, paused: bool) -> String {
    let mut words = String::from("Finanzarchiv");
    match waiting {
        0 => {}
        1 => words.push_str(" · 1 Dokument wartet in Prüfen"),
        more => words.push_str(&format!(" · {more} Dokumente warten in Prüfen")),
    }
    if paused {
        words.push_str(" · Eingang pausiert");
    }
    words
}

/// The count beside the icon in the menu bar of the Mac, none while nothing waits.
pub fn tray_title(waiting: u32) -> Option<String> {
    (waiting > 0).then(|| waiting.to_string())
}

/// How many documents wait in "Prüfen" now.
pub fn waiting(conn: &Connection) -> rusqlite::Result<u32> {
    Ok(crate::review::groups(conn)?
        .iter()
        .map(|(_, count)| count)
        .sum())
}

/// `waiting` for the tray: a count that cannot be read is told and is `None`, so the tray keeps what it showed rather
/// than saying that nothing waits.
pub fn waiting_now(conn: &Connection) -> Option<u32> {
    waiting(conn)
        .inspect_err(|_| crate::log::problem("Die Zahl in Prüfen ließ sich nicht lesen"))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::{self, Opened};

    #[test]
    fn keeping_on_is_off_at_the_start_and_follows_the_owner() {
        let dir = tempfile::tempdir().unwrap();
        let Opened::Ready(ready) =
            archive::open(&dir.path().join(archive::FILE_NAME), crate::testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        let conn = ready.connection();
        assert!(!keep_running(conn).unwrap(), "off at the start");
        set_keep_running(conn, true).unwrap();
        assert!(keep_running(conn).unwrap());
        set_keep_running(conn, false).unwrap();
        assert!(!keep_running(conn).unwrap());
        assert_eq!(waiting(conn).unwrap(), 0);
    }

    #[test]
    fn keeping_on_that_cannot_be_read_is_an_error_and_not_off() {
        let dir = tempfile::tempdir().unwrap();
        let Opened::Ready(ready) =
            archive::open(&dir.path().join(archive::FILE_NAME), crate::testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        let conn = ready.connection();
        conn.execute_batch("DROP TABLE settings").unwrap();
        assert!(keep_running(conn).is_err());
    }

    #[test]
    fn a_count_of_pruefen_that_cannot_be_read_is_no_count_and_not_nothing_waiting() {
        let dir = tempfile::tempdir().unwrap();
        let Opened::Ready(ready) =
            archive::open(&dir.path().join(archive::FILE_NAME), crate::testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        let conn = ready.connection();
        assert_eq!(waiting_now(conn), Some(0));
        conn.execute_batch("ALTER TABLE documents RENAME TO documents_away")
            .unwrap();
        assert_eq!(waiting_now(conn), None);
    }

    #[test]
    fn the_tray_says_what_waits_and_the_start_with_the_computer_is_told_by_its_argument() {
        assert_eq!(tray_words(0, false), "Finanzarchiv");
        assert_eq!(
            tray_words(1, false),
            "Finanzarchiv · 1 Dokument wartet in Prüfen"
        );
        assert_eq!(
            tray_words(3, true),
            "Finanzarchiv · 3 Dokumente warten in Prüfen · Eingang pausiert"
        );
        assert_eq!(tray_title(0), None);
        assert_eq!(tray_title(4).as_deref(), Some("4"));
        let args = |list: &[&str]| list.iter().map(|one| (*one).to_owned()).collect::<Vec<_>>();
        assert!(started_hidden(&args(&["finanzarchiv2", START_HIDDEN])));
        assert!(!started_hidden(&args(&["finanzarchiv2", "rechnung.pdf"])));
    }
}
