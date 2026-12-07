//! The commands the window may call. Each is written once here, the TypeScript bindings in
//! `src/bindings.ts` are generated from them, and a test fails when they drift apart.

pub mod background;
pub mod balances;
pub mod breakdown;
pub mod chat;
pub mod days;
pub mod dialog;
pub mod document_view;
pub mod documents;
pub mod evaluations;
pub mod export;
pub mod folders;
pub mod hand;
pub mod hints;
pub mod joined;
pub mod konten;
pub mod mail;
pub mod money;
pub mod names;
pub mod paid_by;
pub mod parties;
pub mod recurring;
pub mod review;
pub mod salary;
pub mod settings;
pub mod taxes;

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::State;

use crate::archive::{Archive, Opened, Snapshot};

/// The reading connection of the window, `None` while the archive is not ready. Its own lock is held only by
/// readers, so a list does not wait for a writer that holds the archive.
pub struct Reading(pub Mutex<Option<rusqlite::Connection>>);

/// Runs a command that only reads on the reading connection, or on the archive when there is none.
pub fn read<T>(
    reading: &Reading,
    archive: &Mutex<Opened>,
    run: impl FnOnce(&rusqlite::Connection) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    // A reader that broke off leaves the lock poisoned: the archive answers in its place.
    if let Ok(guard) = reading.0.lock()
        && let Some(conn) = guard.as_ref()
    {
        return run(conn);
    }
    with_ready(archive, run)
}

/// Runs a command on the connection of the archive, which it holds until the command ends.
pub(crate) fn with_ready<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&rusqlite::Connection) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    with_archive(archive, |ready| run(ready.connection()))
}

/// As `with_ready`, for a command that needs the path of the archive too.
pub(crate) fn with_archive<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&Archive) -> Result<T, CommandError>,
) -> Result<T, CommandError> {
    let opened = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return Err(CommandError::archive_not_ready());
    };
    run(ready)
}

/// The place of a value on its page as the window draws it: left, top, width and height as fractions of the page.
/// `rect` is left, bottom, right, top in PDF points from the lower left corner.
pub(crate) fn mark_on_page(
    [left, bottom, right, top]: [f64; 4],
    (width, height): (f64, f64),
) -> Vec<f64> {
    vec![
        left / width,
        (height - top) / height,
        (right - left) / width,
        (top - bottom) / height,
    ]
}

/// It never carries the text of a library, which could quote a document.
#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
pub struct CommandError {
    pub kind: ErrorKind,
    pub message: String,
}

#[derive(Debug, Clone, Copy, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ErrorKind {
    /// A fault of the app itself. Restarting it is the owner's way out.
    Internal,
    ArchiveNotReady,
    NotFound,
    /// The owner's answer was not taken, the message says why.
    Refused,
}

impl CommandError {
    pub(crate) fn refused(message: String) -> Self {
        Self {
            kind: ErrorKind::Refused,
            message,
        }
    }

    /// Logged with the place in the command that met it.
    #[track_caller]
    pub(crate) fn internal() -> Self {
        crate::log::problem_of("Ein Befehl des Fensters schlug fehl", "intern");
        Self {
            kind: ErrorKind::Internal,
            message: "Ein interner Fehler ist aufgetreten. Bitte starte Finanzarchiv neu.".into(),
        }
    }

    #[track_caller]
    pub(crate) fn not_found() -> Self {
        crate::log::problem_of("Ein Befehl des Fensters fand nichts", "nicht gefunden");
        Self {
            kind: ErrorKind::NotFound,
            message: "Das Dokument oder die Seite gibt es nicht.".into(),
        }
    }

    pub(crate) fn archive_not_ready() -> Self {
        Self {
            kind: ErrorKind::ArchiveNotReady,
            message: "Das Archiv ist nicht bereit, deshalb wurde nichts importiert.".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppStatus {
    pub version: String,
    pub archive: ArchiveStatus,
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum ArchiveStatus {
    Ready,
    Damaged { snapshots: Vec<SnapshotInfo> },
    Missing { snapshots: Vec<SnapshotInfo> },
}

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotInfo {
    pub name: String,
    /// UTC, ISO 8601.
    pub taken_at: String,
}

impl From<&Snapshot> for SnapshotInfo {
    fn from(snapshot: &Snapshot) -> Self {
        Self {
            name: snapshot
                .path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                // A snapshot is found by its file name, so it has one.
                .unwrap_or_default(),
            taken_at: snapshot.taken_at.to_string(),
        }
    }
}

impl From<&Opened> for ArchiveStatus {
    fn from(opened: &Opened) -> Self {
        let infos = |snapshots: &[Snapshot]| snapshots.iter().map(SnapshotInfo::from).collect();
        match opened {
            Opened::Ready(_) => Self::Ready,
            Opened::Damaged { snapshots } => Self::Damaged {
                snapshots: infos(snapshots),
            },
            Opened::Missing { snapshots } => Self::Missing {
                snapshots: infos(snapshots),
            },
            // Only at the end of the app, when no view asks any more.
            Opened::Closed => Self::Missing {
                snapshots: Vec::new(),
            },
        }
    }
}

#[tauri::command(async)]
#[specta::specta]
pub fn app_status(
    app: tauri::AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
) -> Result<AppStatus, CommandError> {
    let opened = crate::archive::lock(&archive);
    Ok(AppStatus {
        version: app.package_info().version.to_string(),
        archive: ArchiveStatus::from(&*opened),
    })
}

pub fn builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new()
        .commands(tauri_specta::collect_commands![
            app_status,
            documents::intake::import_files,
            documents::intake::import_folder,
            documents::intake::intake_overview,
            documents::intake::set_intake_paused,
            documents::intake::dismiss_failed,
            documents::list::list_documents,
            documents::list::overdue_invoices,
            documents::list::filed_summary,
            documents::found::search_documents,
            documents::found::quick_search,
            documents::pages::page_image,
            documents::pages::mail_text,
            documents::found::document_checks,
            documents::found::undo_filing,
            review::review_groups,
            review::review_questions,
            review::answer_question,
            review::delete_duplicate,
            paid_by::paid_by_offer,
            paid_by::mark_paid_by,
            paid_by::undo_paid_by,
            paid_by::mark_paid_outside,
            paid_by::undo_paid_outside,
            names::name_templates,
            names::set_name_template,
            names::rename_document,
            money::accounts::list_accounts,
            money::page::list_bookings,
            money::list_booking_months,
            money::detail::set_needs_no_document,
            money::detail::booking_detail,
            money::detail::link_to_booking,
            money::list_orders,
            money::accounts::rename_account,
            money::accounts::account_kind_options,
            money::accounts::set_account_kind,
            background::background_settings,
            background::set_start_with_computer,
            background::set_keep_running,
            hand::create_hand_account,
            hand::set_opening_balance,
            hand::add_hand_booking,
            hand::change_hand_booking,
            hand::remove_hand_booking,
            hand::undo_hand_change,
            hand::move_to_hand_account,
            hand::hand_account_removal,
            hand::remove_hand_account,
            hand::set_depot_value,
            hand::remove_depot_value,
            evaluations::evaluation_years,
            evaluations::evaluation_period,
            evaluations::evaluation_steps,
            days::start_days,
            konten::account_months,
            konten::account_statements,
            konten::account_pairs,
            evaluations::balance_days,
            recurring::list_recurring,
            recurring::not_recurring,
            salary::salary_period,
            balances::balances_by_month,
            hints::list_hints,
            hints::dismiss_hint,
            hints::undismiss_hint,
            taxes::tax_categories,
            taxes::tax_years,
            taxes::tax_year,
            taxes::tax_beside,
            taxes::assign_tax,
            taxes::tax_assignment,
            taxes::unassign_tax,
            taxes::set_tax_profile,
            chat::list_chats,
            chat::chat_messages,
            chat::delete_chat,
            chat::search_chats,
            chat::pin_chat,
            chat::rename_chat,
            chat::chat_breakdown,
            chat::chat_starters,
            chat::ask_chat,
            settings::archive_info,
            settings::model_status,
            settings::list_models,
            settings::choose_model,
            settings::set_workers,
            settings::set_without_model,
            settings::recheck_model,
            settings::trash_info,
            settings::reveal_trash,
            settings::empty_trash,
            export::export_tax_year,
            export::export_tax_year_anyway,
            export::export_documents,
            export::export_bookings,
            export::reveal_export,
            document_view::detail::document_detail,
            document_view::documents_by_month,
            document_view::sender_documents,
            document_view::page_text,
            document_view::statement_table,
            document_view::files::delete_document,
            document_view::files::delete_documents,
            document_view::files::open_document,
            joined::joined_of,
            document_view::files::reveal_document,
            document_view::files::reveal_log,
            document_view::corrections::correct_value,
            document_view::corrections::undo_correction,
            document_view::corrections::change_kind,
            document_view::corrections::document_fields,
            document_view::corrections::document_question,
            document_view::orders::set_order_needs_invoice,
            document_view::orders::order_invoice_candidates,
            document_view::orders::assign_order_invoice,
            money::categories::list_categories,
            money::categories::add_category,
            money::categories::rename_category,
            money::categories::remove_category,
            money::categories::choose_category,
            parties::list_parties,
            parties::party_spellings,
            parties::rename_party,
            parties::set_party_category,
            parties::merge_parties,
            parties::split_spelling,
            parties::undo_party_change,
            money::undo_link,
            money::undo_move,
            folders::list_folders,
            folders::add_folder,
            folders::add_folder_anyway,
            folders::folder_left_out,
            folders::remove_folder,
            folders::move_inbox,
            folders::open_folder,
            folders::downloads_state,
            folders::set_downloads,
            folders::recheck_downloads,
            folders::recheck_folders,
            mail::list_mailboxes,
            mail::add_mailbox,
            mail::test_mailbox,
            mail::remove_mailbox,
            mail::read_mail_now,
        ])
        .events(tauri_specta::collect_events![
            documents::IntakeChanged,
            documents::DropHover,
            documents::Dropped,
            crate::menu::MenuChosen,
            chat::ChatStepDone
        ])
        // The widths the core renders a page at, so the window asks only for those.
        .constant("PAGE_WIDTHS", crate::previews::WIDTHS)
        .error_handling(tauri_specta::ErrorHandlingMode::Result)
}

/// With the line endings of the repository.
pub fn bindings() -> Result<String, String> {
    let dir = tempfile_dir()?;
    let path = dir.join("bindings.ts");
    builder()
        .export(specta_typescript::Typescript::default(), &path)
        .map_err(|error| error.to_string())?;
    let text = std::fs::read_to_string(&path).map_err(|error| error.to_string())?;
    // A folder left in the temporary files of the system costs nothing the bindings need.
    let _ = std::fs::remove_dir_all(&dir);
    Ok(text.replace("\r\n", "\n"))
}

fn tempfile_dir() -> Result<std::path::PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("finanzarchiv2-bindings-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn committed_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../src/bindings.ts")
    }

    /// A command without `async` runs on the main thread of Tauri 2 and holds the window while it works
    /// (`knowledge/decision-stack.md`). Every command is `async` or runs in the thread pool.
    #[test]
    fn no_command_runs_on_the_main_thread() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        let mut stack = vec![dir];
        while let Some(at) = stack.pop() {
            for entry in std::fs::read_dir(&at).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    let text = std::fs::read_to_string(&path).unwrap();
                    let lines: Vec<&str> = text.lines().collect();
                    for (at, line) in lines.iter().enumerate() {
                        if line.trim() != "#[tauri::command]" {
                            continue;
                        }
                        let signature = lines[at + 1..(at + 4).min(lines.len())]
                            .iter()
                            .find(|next| next.trim_start().starts_with("pub "));
                        if signature.is_some_and(|next| !next.contains("async fn")) {
                            found.push(format!("{}:{}", path.display(), at + 1));
                        }
                    }
                }
            }
        }
        assert!(found.is_empty(), "commands on the main thread: {found:?}");
    }

    /// Every query the reading connection runs reads only: a hidden write would fail there.
    #[test]
    fn the_reading_commands_write_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(crate::archive::FILE_NAME);
        let crate::archive::Opened::Ready(ready) =
            crate::archive::open(&path, crate::testing::t0()).unwrap()
        else {
            panic!("not ready")
        };
        let account = crate::statements::account_of(
            ready.connection(),
            "DE89370400440532013000",
            Some("Beispielbank eG"),
            crate::testing::t0(),
        )
        .unwrap();
        ready
            .connection()
            .execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-03-02', -1250, 'Lastschrift', 'Beispiel Markt', 'Einkauf')",
                [account],
            )
            .unwrap();
        let reader = crate::archive::open_reader(&path).unwrap();
        let filter = money::BookingFilter {
            account: None,
            from: None,
            to: None,
            category: None,
            text: Some("Markt".into()),
            offset: 0,
            limit: 50,
            around: Some(1),
            direction: None,
            without_category: None,
            party: None,
            bookings: None,
            except_categories: None,
            document: Some("without".into()),
        };
        assert_eq!(money::bookings_page(&reader, &filter).unwrap().total, 1);
        money::detail_of(&reader, 1).unwrap();
        documents::document_rows(&reader).unwrap();
        assert!(paid_by::offer_row(&reader, 1).is_err());
        documents::filed_of(&reader, "").unwrap();
        balances::balances_row(&reader).unwrap();
        evaluations::period_row(&reader, crate::evaluations::Period::year(2026).unwrap()).unwrap();
        taxes::year_row(&reader, 2026).unwrap();
        for (key, _) in crate::review::groups(&reader).unwrap() {
            crate::review::questions(&reader, &key).unwrap();
        }
        crate::accounts::list(&reader, jiff::civil::date(9999, 12, 31)).unwrap();
        crate::evaluations::years(&reader).unwrap();
        crate::taxes::years(&reader).unwrap();
    }

    #[test]
    fn a_reading_command_does_not_wait_for_a_writer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(crate::archive::FILE_NAME);
        let opened = crate::archive::open(&path, crate::testing::t0()).unwrap();
        let archive = Arc::new(Mutex::new(opened));
        let reading = Reading(Mutex::new(Some(
            crate::archive::open_reader(&path).unwrap(),
        )));
        let held = archive.lock().unwrap();
        let crate::archive::Opened::Ready(ready) = &*held else {
            panic!("not ready")
        };
        ready.connection().execute_batch("BEGIN IMMEDIATE").unwrap();
        ready
            .connection()
            .execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
                 VALUES (?1, 'pdf', 'invoice', 'a.pdf', 1, 'dialog', 'x', 'filed')",
                [format!("{:064x}", 1)],
            )
            .unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let other = Arc::clone(&archive);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                let summary = read(&reading, &other, |conn| documents::filed_of(conn, "")).unwrap();
                sender.send(summary.filed).unwrap();
            });
            let read_while_held = receiver.recv_timeout(std::time::Duration::from_secs(2));
            assert_eq!(
                read_while_held,
                Ok(0),
                "the reader sees what was committed, at once"
            );
        });
        ready.connection().execute_batch("COMMIT").unwrap();
        drop(held);
        let after = read(&reading, &archive, |conn| documents::filed_of(conn, "")).unwrap();
        assert_eq!(after.filed, 1);
        let refused = read(&reading, &archive, |conn| {
            conn.execute("DELETE FROM documents", [])
                .map_err(|_| CommandError::internal())
        });
        assert!(refused.is_err());
    }

    #[test]
    fn bindings_are_current() {
        let committed = std::fs::read_to_string(committed_path())
            .unwrap_or_default()
            .replace("\r\n", "\n");
        assert!(
            committed == bindings().unwrap(),
            "src/bindings.ts does not match the commands. Regenerate it with `npm run bindings`."
        );
    }

    #[test]
    #[ignore = "writes src/bindings.ts, run by npm run bindings"]
    fn write_bindings() {
        std::fs::write(committed_path(), bindings().unwrap()).unwrap();
    }

    #[test]
    fn the_state_of_the_archive_reaches_the_window() {
        let snapshot = Snapshot {
            path: PathBuf::from("Sicherungen/finanzarchiv-20261125T080000Z-taeglich.db"),
            taken_at: "2026-11-25T08:00:00Z".parse().unwrap(),
        };
        let status = ArchiveStatus::from(&Opened::Damaged {
            snapshots: vec![snapshot],
        });
        assert_eq!(
            status,
            ArchiveStatus::Damaged {
                snapshots: vec![SnapshotInfo {
                    name: "finanzarchiv-20261125T080000Z-taeglich.db".into(),
                    taken_at: "2026-11-25T08:00:00Z".into(),
                }]
            }
        );
        let json = serde_json::to_value(&status).unwrap();
        assert_eq!(json["state"], "damaged");
        assert_eq!(json["snapshots"][0]["takenAt"], "2026-11-25T08:00:00Z");
    }

    #[test]
    fn an_archive_that_is_not_ready_names_no_import() {
        let error = CommandError::archive_not_ready();
        assert_eq!(error.kind, ErrorKind::ArchiveNotReady);
        assert!(!error.message.contains("import"), "{}", error.message);
    }

    #[test]
    fn an_error_says_its_kind_and_a_german_sentence() {
        let json = serde_json::to_value(CommandError::internal()).unwrap();
        assert_eq!(json["kind"], "internal");
        assert!(
            json["message"]
                .as_str()
                .unwrap()
                .contains("Finanzarchiv neu")
        );
    }
}
