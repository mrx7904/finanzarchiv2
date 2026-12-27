//! What a start brings up to date in an archive before the parts of the core work on it. It runs beside the window,
//! which reads and writes the archive between two steps.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::Connection;

use crate::archive::Opened;
use crate::changes::{self, Action};
use crate::{
    archive, categorize, checks, dates, documents, folders, links, log, mail, moves, orders,
    parties, payments, pdf, readers, statements,
};

/// How long the archive is left free between two documents read again. The lock is not fair: taken again at once, it
/// would keep a command of the window waiting until the last document.
const BETWEEN_DOCUMENTS: Duration = Duration::from_millis(1);

/// Brings up to date what an older version read, checked or named otherwise, and what can only be settled once
/// every document is in. A step that fails is logged and the next one runs. The order
/// holds rules, each named at its step. An archive that closes meanwhile ends it, and the next start goes on.
pub(crate) fn catch_up(archive: &Mutex<Opened>, pdfium: Option<&'static pdf::Pdfium>) {
    on_archive(archive, |conn, root| catch_up_files(conn, root, pdfium));
    read_outdated(archive);
    on_archive(archive, catch_up_checks);
    on_archive(archive, catch_up_mail);
    on_archive(archive, |conn, _| catch_up_parties(conn));
    on_archive(archive, |conn, _| catch_up_categories(conn));
    on_archive(archive, catch_up_payments);
}

/// Runs `step` with the archive held, `None` when it is not open.
fn on_archive<T>(archive: &Mutex<Opened>, step: impl FnOnce(&Connection, &Path) -> T) -> Option<T> {
    let opened = archive::lock(archive);
    let Opened::Ready(ready) = &*opened else {
        return None;
    };
    Some(step(
        ready.connection(),
        &documents::archive_root(ready.path()),
    ))
}

/// Reads again what an older version of the readers read, the archive held for one document at a time: with many
/// documents this takes the longest of all steps.
fn read_outdated(archive: &Mutex<Opened>) {
    let mut after = 0;
    loop {
        let read = on_archive(archive, |conn, _| {
            by_rule(conn, "readers.read-outdated", |conn| {
                readers::read_next_outdated(conn, after, Timestamp::now())
            })
        });
        match read {
            Some(Ok(Some(document))) => after = document,
            Some(Err(_)) => {
                log::problem("Ältere Dokumente ließen sich nicht neu lesen");
                return;
            }
            Some(Ok(None)) | None => return,
        }
        std::thread::sleep(BETWEEN_DOCUMENTS);
    }
}

/// The kind of the documents and what their files carry, before they are read again.
fn catch_up_files(conn: &Connection, root: &Path, pdfium: Option<&'static pdf::Pdfium>) {
    if by_rule(
        conn,
        "documents.classify-missing",
        documents::classify_missing,
    )
    .is_err()
    {
        log::problem("Die Art älterer Dokumente ließ sich nicht bestimmen");
    }
    if let Some(pdfium) = pdfium {
        // Files of a watched folder refused while PDFium was missing are taken now.
        if by_rule(
            conn,
            "folders.forget-refused-without-pdf",
            folders::forget_refused_without_pdf,
        )
        .is_err()
        {
            log::problem("Ohne PDFium abgelehnte Dateien ließen sich nicht erneut vormerken");
        }
        if by_rule(conn, "e-invoice.extract-missing", |conn| {
            readers::e_invoice::extract_missing(conn, root, pdfium)
        })
        .is_err()
        {
            log::problem("E-Rechnungen älterer Dokumente ließen sich nicht suchen");
        }
    }
}

fn catch_up_checks(conn: &Connection, root: &Path) {
    if by_rule(conn, "parties.refold", |conn| {
        parties::refold(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Die Partner ließen sich nicht neu zusammenfassen");
    }
    if by_rule(conn, "statements.overlap", statements::overlap::join_all).is_err() {
        log::problem("Überlappende Kontoauszüge ließen sich nicht abgleichen");
    }
    if by_rule(conn, "moves.find", |conn| {
        moves::find(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Umbuchungen zwischen eigenen Konten ließen sich nicht suchen");
    }
    if by_rule(conn, "checks.supersede-statement-rule", |conn| {
        checks::supersede_statement_rule(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Die Kontoauszüge ließen sich nicht neu prüfen");
    }
    if by_rule(
        conn,
        "checks.recheck-payslips-once",
        checks::recheck_payslips_once,
    )
    .is_err()
    {
        log::problem("Die Gehaltsabrechnungen ließen sich nicht neu prüfen");
    }
    if by_rule(conn, "dates.recheck-once", |conn| {
        dates::recheck_once(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Die Daten der Dokumente ließen sich nicht prüfen");
    }
    if by_rule(conn, "checks.requeue-unchecked", |conn| {
        checks::requeue_unchecked(conn, root, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Ungeprüfte Dokumente ließen sich nicht in den Eingang legen");
    }
}

fn catch_up_mail(conn: &Connection, root: &Path) {
    if by_rule(conn, "mail.replace-pdfs", |conn| {
        mail::reader::replace_mail_pdfs(conn, root)
    })
    .is_err()
    {
        log::problem("Die PDFs von Mails ließen sich nicht ersetzen");
    }
    if by_rule(conn, "mail.kind-hints", |conn| {
        mail::reader::apply_hints(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Dokumente aus Mails ließen sich nicht neu einordnen");
    }
    if by_rule(conn, "checks.recheck-missing-tax", |conn| {
        checks::recheck_missing_tax(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Wartende Belege ließen sich nicht neu prüfen");
    }
}

fn catch_up_parties(conn: &Connection) {
    if by_rule(conn, "parties.payees", |conn| {
        parties::payees(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Die Empfänger von PayPal-Buchungen ließen sich nicht zuordnen");
    }
    // A document belongs to its sender as read now, before the payees follow the documents: the other way round a
    // booking would go to the party of a stale sender.
    if by_rule(conn, "parties.follow-senders", |conn| {
        parties::follow_senders(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Die Dokumente ließen sich nicht ihren Absendern nachführen");
    }
    if by_rule(
        conn,
        "parties.payees-by-documents",
        parties::payees_by_documents,
    )
    .is_err()
    {
        log::problem("Die Empfänger aus verknüpften Belegen ließen sich nicht zuordnen");
    }
    if by_rule(conn, "parties.name-by-use", parties::near::name_by_use).is_err() {
        log::problem("Partner ließen sich nicht nach ihren Schreibweisen benennen");
    }
    if by_rule(conn, "parties.name-chains", parties::near::name_chains).is_err() {
        log::problem("Ketten von Partnern ließen sich nicht benennen");
    }
    if by_rule(conn, "parties.merge-alike", |conn| {
        parties::near::merge_alike(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Doppelte Partner ließen sich nicht zusammenführen");
    }
}

/// The categories and the tax rules, after the parties are settled.
fn catch_up_categories(conn: &Connection) {
    // After the payees, so a fee moved to its own party does not look like the shop's.
    if by_rule(
        conn,
        "categorize.rules-over-model",
        categorize::rules_over_model,
    )
    .is_err()
    {
        log::problem("Die Kategorien nach Regeln ließen sich nicht setzen");
    }
    if by_rule(
        conn,
        "categorize.ask-again-once",
        categorize::ask_again_once,
    )
    .is_err()
    {
        log::problem("Partner ohne Kategorie ließen sich nicht erneut vormerken");
    }
    if by_rule(
        conn,
        "categorize.ask-other-again-once",
        categorize::ask_other_again_once,
    )
    .is_err()
    {
        log::problem("Partner unter Sonstige Ausgaben ließen sich nicht erneut vormerken");
    }
    // After the documents followed their senders and the parties were merged, so each rule sees its party as it is.
    if by_rule(conn, "taxes.rules", |conn| {
        crate::taxes::rules::apply_all(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Die Steuerregeln nach Absender ließen sich nicht anwenden");
    }
}

fn catch_up_payments(conn: &Connection, root: &Path) {
    match by_rule(conn, "payments.merge-twins", |conn| {
        payments::merge_twins(conn, root, Timestamp::now())
    }) {
        Ok(merged) if merged.failed > 0 => {
            log::problem("Doppelte PayPal-Mails ließen sich nicht in den Papierkorb legen");
        }
        Ok(_) => {}
        Err(_) => log::problem("Doppelte PayPal-Mails ließen sich nicht zusammenführen"),
    }
    if by_rule(conn, "payments.recheck", |conn| {
        payments::recheck(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("PayPal-Zahlungen ließen sich nicht neu prüfen");
    }
    if by_rule(conn, "payments.pair", |conn| {
        payments::pair(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("PayPal-Belege ließen sich nicht mit ihren Rechnungen paaren");
    }
    if by_rule(conn, "orders.match-invoices", orders::match_invoices).is_err() {
        log::problem("Bestellungen ließen sich nicht ihren Rechnungen zuordnen");
    }
    if by_rule(conn, "links.find", |conn| {
        links::find(conn, Timestamp::now())
    })
    .is_err()
    {
        log::problem("Dokumente ließen sich nicht ihren Buchungen zuordnen");
    }
}

/// Runs one step as a change of the log by the rule `rule`, so "Warum?" names it.
fn by_rule<T>(
    conn: &Connection,
    rule: &'static str,
    step: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    changes::by_rule(conn, Action::CatchUp, rule, step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::documents::{Outcome, Source};
    use crate::kinds::Kind;
    use crate::testing;

    const OUTDATED: i64 = 12;

    /// An archive with invoices no version of the readers read yet.
    fn archive_with_outdated() -> (tempfile::TempDir, Mutex<Opened>) {
        let (dir, ready) = testing::ready_archive();
        for number in 0..OUTDATED {
            outdated_invoice(ready.connection(), dir.path(), number);
        }
        (dir, Mutex::new(Opened::Ready(ready)))
    }

    fn outdated_invoice(conn: &Connection, dir: &Path, number: i64) {
        let bytes = testing::pdf(&[
            "Beispiel Stadtwerke GmbH",
            &format!("Rechnungsnummer R-{number}"),
            "Rechnungsbetrag 11,90",
        ]);
        let Outcome::Added { id } = documents::import_bytes(
            conn,
            &dir.join("Archiv"),
            Some(testing::pdfium()),
            &bytes,
            "r.pdf",
            Source::Dialog,
            testing::t0(),
        ) else {
            panic!("not added")
        };
        let read = crate::pages::read(testing::pdfium(), &bytes).unwrap();
        documents::save_pages(conn, id, &read, "text").unwrap();
        documents::set_kind(conn, id, Kind::Invoice, &["rechnungsnummer"]).unwrap();
    }

    fn left(conn: &Connection) -> i64 {
        conn.query_row(
            "SELECT count(*) FROM documents WHERE read_version < ?1",
            [readers::READERS_VERSION],
            |row| row.get(0),
        )
        .unwrap()
    }

    /// Takes the archive as a command of the window does, until some but not all documents are read again, and runs
    /// `then` on it there. Panics when the catching up never let it in between.
    fn in_between(archive: &Mutex<Opened>, then: impl FnOnce(&mut Opened)) {
        loop {
            let mut opened = archive::lock(archive);
            let Opened::Ready(ready) = &*opened else {
                panic!("not ready")
            };
            match left(ready.connection()) {
                0 => panic!("the archive was held until the last document"),
                OUTDATED => {}
                _ => return then(&mut opened),
            }
            drop(opened);
            std::thread::yield_now();
        }
    }

    #[test]
    fn the_window_gets_the_archive_while_older_documents_are_read_again() {
        let (_dir, archive) = archive_with_outdated();
        std::thread::scope(|scope| {
            scope.spawn(|| catch_up(&archive, None));
            in_between(&archive, |_| {});
        });
        testing::with_connection(&archive, |conn| assert_eq!(left(conn), 0));
    }

    #[test]
    fn an_app_that_ends_while_catching_up_keeps_what_was_read_and_goes_on_at_the_next_start() {
        let (dir, archive) = archive_with_outdated();
        std::thread::scope(|scope| {
            scope.spawn(|| catch_up(&archive, None));
            in_between(&archive, |opened| archive::close(opened).unwrap());
        });
        assert!(matches!(&*archive::lock(&archive), Opened::Closed));
        let again = Mutex::new(Opened::Ready(testing::ready_at(dir.path())));
        testing::with_connection(&again, |conn| {
            assert!((1..OUTDATED).contains(&left(conn)));
        });
        catch_up(&again, None);
        testing::with_connection(&again, |conn| assert_eq!(left(conn), 0));
    }

    #[test]
    fn a_document_that_cannot_be_read_again_is_told() {
        let (_dir, archive) = archive_with_outdated();
        testing::with_connection(&archive, |conn| {
            conn.execute_batch("ALTER TABLE field_values RENAME TO field_values_gone")
                .unwrap();
        });
        log::told::taken();
        read_outdated(&archive);
        assert_eq!(
            log::told::taken(),
            ["Ältere Dokumente ließen sich nicht neu lesen"]
        );
    }

    /// Runs `steps` on an archive whose table `gone` cannot be read, and gives what they told.
    fn told_without(gone: &str, steps: impl FnOnce(&Connection, &Path)) -> Vec<&'static str> {
        let (dir, ready) = crate::testing::ready_archive();
        let conn = ready.connection();
        conn.execute_batch(&format!("ALTER TABLE {gone} RENAME TO {gone}_gone"))
            .unwrap();
        log::told::taken();
        steps(conn, dir.path());
        log::told::taken()
    }

    #[test]
    fn every_step_that_merges_parties_runs_and_tells_its_failure() {
        let told = told_without("parties", |conn, _| catch_up_parties(conn));
        for step in [
            "Partner ließen sich nicht nach ihren Schreibweisen benennen",
            "Ketten von Partnern ließen sich nicht benennen",
            "Doppelte Partner ließen sich nicht zusammenführen",
        ] {
            assert!(told.contains(&step), "{step} in {told:?}");
        }
    }

    #[test]
    fn every_step_that_matches_paypal_and_orders_runs_and_tells_its_failure() {
        let told = told_without("field_values", catch_up_payments);
        for step in [
            "Doppelte PayPal-Mails ließen sich nicht zusammenführen",
            "PayPal-Zahlungen ließen sich nicht neu prüfen",
            "PayPal-Belege ließen sich nicht mit ihren Rechnungen paaren",
            "Bestellungen ließen sich nicht ihren Rechnungen zuordnen",
        ] {
            assert!(told.contains(&step), "{step} in {told:?}");
        }
    }

    #[test]
    fn every_step_of_the_catch_up_logs_a_text_of_its_own() {
        let code = include_str!("catch_up.rs");
        let code = &code[..code.find("#[cfg(test)]").unwrap()];
        let texts: Vec<&str> = code
            .split("log::problem(\"")
            .skip(1)
            .map(|rest| &rest[..rest.find('"').unwrap()])
            .collect();
        let mut once = texts.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), texts.len(), "{texts:?}");
    }
}
