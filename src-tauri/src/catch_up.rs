//! What a start brings up to date in an archive before the parts of the core work on it.

use std::path::Path;

use jiff::Timestamp;
use rusqlite::Connection;

use crate::{
    archive, categorize, checks, dates, documents, folders, links, log, mail, moves, orders,
    parties, payments, pdf, readers, statements,
};

/// Brings up to date what an older version read, checked or named otherwise, and what can only be settled once
/// every document is in. A step that fails is logged and the next one runs. The order
/// holds rules, each named at its step.
pub(crate) fn catch_up(ready: &archive::Archive, pdfium: Option<&'static pdf::Pdfium>) {
    let conn = ready.connection();
    let root = documents::archive_root(ready.path());
    catch_up_reading(conn, &root, pdfium);
    catch_up_checks(conn, &root);
    catch_up_mail(conn, &root);
    catch_up_parties(conn);
    catch_up_payments(conn, &root);
}

fn catch_up_reading(conn: &Connection, root: &Path, pdfium: Option<&'static pdf::Pdfium>) {
    if documents::classify_missing(conn).is_err() {
        log::problem("Die Art älterer Dokumente ließ sich nicht bestimmen");
    }
    if let Some(pdfium) = pdfium {
        // Files of a watched folder refused while PDFium was missing are taken now.
        if folders::forget_refused_without_pdf(conn).is_err() {
            log::problem("Ohne PDFium abgelehnte Dateien ließen sich nicht erneut vormerken");
        }
        if readers::e_invoice::extract_missing(conn, root, pdfium).is_err() {
            log::problem("E-Rechnungen älterer Dokumente ließen sich nicht suchen");
        }
    }
    if readers::read_outdated(conn, Timestamp::now()).is_err() {
        log::problem("Ältere Dokumente ließen sich nicht neu lesen");
    }
}

fn catch_up_checks(conn: &Connection, root: &Path) {
    if parties::refold(conn, Timestamp::now()).is_err() {
        log::problem("Die Partner ließen sich nicht neu zusammenfassen");
    }
    if statements::overlap::join_all(conn).is_err() {
        log::problem("Überlappende Kontoauszüge ließen sich nicht abgleichen");
    }
    if moves::find(conn, Timestamp::now()).is_err() {
        log::problem("Umbuchungen zwischen eigenen Konten ließen sich nicht suchen");
    }
    if checks::supersede_statement_rule(conn, Timestamp::now()).is_err() {
        log::problem("Die Kontoauszüge ließen sich nicht neu prüfen");
    }
    if checks::recheck_payslips_once(conn).is_err() {
        log::problem("Die Gehaltsabrechnungen ließen sich nicht neu prüfen");
    }
    if dates::recheck_once(conn, Timestamp::now()).is_err() {
        log::problem("Die Daten der Dokumente ließen sich nicht prüfen");
    }
    if checks::requeue_unchecked(conn, root, Timestamp::now()).is_err() {
        log::problem("Ungeprüfte Dokumente ließen sich nicht in den Eingang legen");
    }
}

fn catch_up_mail(conn: &Connection, root: &Path) {
    if mail::reader::replace_mail_pdfs(conn, root).is_err() {
        log::problem("Die PDFs von Mails ließen sich nicht ersetzen");
    }
    if mail::reader::apply_hints(conn, Timestamp::now()).is_err() {
        log::problem("Dokumente aus Mails ließen sich nicht neu einordnen");
    }
    if checks::recheck_missing_tax(conn, Timestamp::now()).is_err() {
        log::problem("Wartende Belege ließen sich nicht neu prüfen");
    }
}

fn catch_up_parties(conn: &Connection) {
    if parties::payees(conn, Timestamp::now()).is_err() {
        log::problem("Die Empfänger von PayPal-Buchungen ließen sich nicht zuordnen");
    }
    // A document belongs to its sender as read now, before the payees follow the documents: the other way round a
    // booking would go to the party of a stale sender.
    if parties::follow_senders(conn, Timestamp::now()).is_err() {
        log::problem("Die Dokumente ließen sich nicht ihren Absendern nachführen");
    }
    if parties::payees_by_documents(conn).is_err() {
        log::problem("Die Empfänger aus verknüpften Belegen ließen sich nicht zuordnen");
    }
    if parties::near::name_by_use(conn).is_err() {
        log::problem("Partner ließen sich nicht nach ihren Schreibweisen benennen");
    }
    if parties::near::name_chains(conn).is_err() {
        log::problem("Ketten von Partnern ließen sich nicht benennen");
    }
    if parties::near::merge_alike(conn, Timestamp::now()).is_err() {
        log::problem("Doppelte Partner ließen sich nicht zusammenführen");
    }
    // After the payees, so a fee moved to its own party does not look like the shop's.
    if categorize::rules_over_model(conn).is_err() {
        log::problem("Die Kategorien nach Regeln ließen sich nicht setzen");
    }
    if categorize::ask_again_once(conn).is_err() {
        log::problem("Partner ohne Kategorie ließen sich nicht erneut vormerken");
    }
    if categorize::ask_other_again_once(conn).is_err() {
        log::problem("Partner unter Sonstige Ausgaben ließen sich nicht erneut vormerken");
    }
    // After the documents followed their senders and the parties were merged, so each rule sees its party as it is.
    if crate::taxes::rules::apply_all(conn, Timestamp::now()).is_err() {
        log::problem("Die Steuerregeln nach Absender ließen sich nicht anwenden");
    }
}

fn catch_up_payments(conn: &Connection, root: &Path) {
    match payments::merge_twins(conn, root, Timestamp::now()) {
        Ok(merged) if merged.failed > 0 => {
            log::problem("Doppelte PayPal-Mails ließen sich nicht in den Papierkorb legen");
        }
        Ok(_) => {}
        Err(_) => log::problem("Doppelte PayPal-Mails ließen sich nicht zusammenführen"),
    }
    if payments::recheck(conn, Timestamp::now()).is_err() {
        log::problem("PayPal-Zahlungen ließen sich nicht neu prüfen");
    }
    if payments::pair(conn, Timestamp::now()).is_err() {
        log::problem("PayPal-Belege ließen sich nicht mit ihren Rechnungen paaren");
    }
    if orders::match_invoices(conn).is_err() {
        log::problem("Bestellungen ließen sich nicht ihren Rechnungen zuordnen");
    }
    if links::find(conn, Timestamp::now()).is_err() {
        log::problem("Dokumente ließen sich nicht ihren Buchungen zuordnen");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
