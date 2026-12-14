//! Commands of the document store and the intake queue. The window never sends a path: the core asks the system
//! dialog itself or receives the dropped paths from the window event.

pub mod found;
pub mod intake;
pub mod list;
pub mod pages;

pub use intake::{DropHover, Dropped, IntakeChanged, enqueue_dropped};
pub use list::{document_rows, filed_of};

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};

    use super::intake::{Queued, enqueue};
    use super::*;
    use crate::archive::Opened;
    use crate::documents::Source;
    use crate::intake::Intake;

    #[test]
    fn start_gets_the_count_and_the_newest_filed_without_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let crate::archive::Opened::Ready(ready) = crate::archive::open(
            &dir.path().join(crate::archive::FILE_NAME),
            crate::testing::t0(),
        )
        .unwrap() else {
            panic!("not ready")
        };
        let conn = ready.connection();
        for (number, state, day) in [
            (1, "filed", "2026-11-01"),
            (2, "filed", "2026-11-25"),
            (3, "waiting", "2026-11-26"),
            (4, "filed", "2026-11-27"),
        ] {
            conn.execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
                 VALUES (?1, 'pdf', 'invoice', ?2, 1, 'dialog', ?3, ?4)",
                rusqlite::params![format!("{number:064x}"), format!("d{number}.pdf"), day, state],
            )
            .unwrap();
        }
        let summary = filed_of(conn, "2026-11-20").unwrap();
        assert_eq!(summary.filed, 3);
        assert_eq!(
            summary
                .recent
                .iter()
                .map(|one| one.name.as_str())
                .collect::<Vec<_>>(),
            ["d4.pdf", "d2.pdf"]
        );
    }

    #[test]
    fn a_row_carries_the_date_its_name_carries_never_the_day_it_came() {
        let dir = tempfile::tempdir().unwrap();
        let crate::archive::Opened::Ready(ready) = crate::archive::open(
            &dir.path().join(crate::archive::FILE_NAME),
            crate::testing::t0(),
        )
        .unwrap() else {
            panic!("not ready")
        };
        let conn = ready.connection();
        for (number, kind, field, value) in [
            (1, "invoice", "invoice_date", "2026-03-02"),
            (2, "statement", "period_to", "2025-02-28"),
            (3, "notice", "date", "2025-07-14"),
            (4, "payslip", "period", "2026-01"),
            (5, "other", "", ""),
        ] {
            conn.execute(
                "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
                 VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', '2026-12-01T08:00:00Z', 'filed')",
                rusqlite::params![format!("{number:064x}"), kind, format!("d{number}.pdf")],
            )
            .unwrap();
            if !field.is_empty() {
                conn.execute(
                    "INSERT INTO field_values (document_id, field, printed, value, reader, read_at)
                     VALUES (?1, ?2, ?3, ?3, 'code:1', '2026-12-01T08:00:00Z')",
                    rusqlite::params![number, field, value],
                )
                .unwrap();
            }
        }
        let mut days: Vec<(String, Option<String>)> = document_rows(conn)
            .unwrap()
            .into_iter()
            .map(|row| (row.original_name, row.day))
            .collect();
        days.sort();
        assert_eq!(
            days,
            [
                ("d1.pdf".to_owned(), Some("2026-03-02".to_owned())),
                ("d2.pdf".to_owned(), Some("2025-02-28".to_owned())),
                ("d3.pdf".to_owned(), Some("2025-07-14".to_owned())),
                ("d4.pdf".to_owned(), Some("2026-01-01".to_owned())),
                ("d5.pdf".to_owned(), None),
            ]
        );
    }

    #[test]
    fn nothing_is_queued_into_an_archive_that_is_not_ready() {
        let archive = Arc::new(Mutex::new(Opened::Damaged {
            snapshots: Vec::new(),
        }));
        let intake = Intake::new(archive, Box::new(|| {}));
        let error = enqueue(&intake, &[PathBuf::from("egal.pdf")], Source::Drop).unwrap_err();
        assert!(error.message.contains("nicht bereit"));
    }

    #[test]
    fn a_queue_that_cannot_be_written_is_named_and_its_cause_logged() {
        let (dir, ready) = crate::testing::ready_archive();
        ready
            .connection()
            .execute_batch(
                "CREATE TRIGGER refused BEFORE INSERT ON intake_jobs BEGIN SELECT RAISE(ABORT, 'voll'); END;",
            )
            .unwrap();
        let file = dir.path().join("rechnung.pdf");
        std::fs::write(&file, b"%PDF-1.4 invented").unwrap();
        let intake = Intake::new(Arc::new(Mutex::new(Opened::Ready(ready))), Box::new(|| {}));
        crate::log::told::taken();

        let error = enqueue(&intake, &[file], Source::Drop).unwrap_err();
        assert!(error.message.contains("Eingang"), "{}", error.message);
        assert!(!error.message.contains("nicht bereit"), "{}", error.message);
        assert_eq!(
            crate::log::told::taken(),
            ["Dateien ließen sich nicht in den Eingang legen"]
        );
    }

    #[test]
    fn an_empty_pick_queues_nothing() {
        let archive = Arc::new(Mutex::new(Opened::Damaged {
            snapshots: Vec::new(),
        }));
        let intake = Intake::new(archive, Box::new(|| {}));
        assert_eq!(
            enqueue(&intake, &[], Source::Dialog).unwrap(),
            Queued { files: 0 }
        );
    }
}
