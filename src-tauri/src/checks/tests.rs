use super::*;
use crate::archive::{self, Opened};
use crate::testing;
use proptest::prelude::*;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

/// A document row of the given kind, without a file: the checks read only the database.
fn document(conn: &Connection, number: u8, kind: Kind) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, text_state)
         VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', ?4, 'text')",
        params![
            format!("{number:064x}"),
            kind.code(),
            format!("d{number}.pdf"),
            testing::t0().to_string()
        ],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// A value as a reader stored it. `line` false gives a value read from the page image.
fn value(
    conn: &Connection,
    document: i64,
    reader: &str,
    field: &str,
    printed: &str,
    value: &str,
    line: bool,
) {
    conn.execute(
        "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, 'x')",
        params![document, field, printed, value, reader, line.then_some(700.0)],
    )
    .unwrap();
}

/// An invoice that passes every check: code and the model agree, the sum holds.
fn good_invoice(conn: &Connection, number: u8, invoice_number: &str) -> i64 {
    let id = document(conn, number, Kind::Invoice);
    for reader in ["code:3", "model:beispiel"] {
        value(conn, id, reader, "gross", "11,90", "1190", true);
    }
    value(conn, id, "code:3", "net", "10,00", "1000", true);
    value(conn, id, "code:3", "vat", "1,90", "190", true);
    value(conn, id, "code:3", "vat_rate", "19 %", "19", true);
    value(
        conn,
        id,
        "code:3",
        "invoice_number",
        invoice_number,
        invoice_number,
        true,
    );
    value(
        conn,
        id,
        "model:beispiel",
        "sender",
        "Beispiel Werkstatt",
        "Beispiel Werkstatt",
        true,
    );
    id
}

fn failed(verdict: &Verdict) -> Vec<&'static str> {
    verdict
        .outcomes
        .iter()
        .filter(|outcome| !outcome.passed)
        .map(|outcome| outcome.check)
        .collect()
}

#[test]
fn an_invoice_that_passes_every_check_is_filed_with_its_decision() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = good_invoice(conn, 1, "R-1");
    let verdict = decide(conn, id, testing::t0()).unwrap();
    assert_eq!(failed(&verdict), Vec::<&str>::new());
    assert_eq!(verdict.rule, Some(RULE_CHECKED));
    let (state, rule, inputs): (String, String, String) = conn
        .query_row(
            "SELECT d.state, x.rule, x.inputs FROM documents d JOIN decisions x ON x.document_id = d.id WHERE d.id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!((state.as_str(), rule.as_str()), ("filed", RULE_CHECKED));
    assert!(inputs.contains("\"gross\""), "the values it saw");
    let shown = shown(conn, id).unwrap();
    assert!(shown.outcomes.iter().all(|(_, _, passed, _)| *passed));
    assert!(
        shown
            .outcomes
            .iter()
            .any(|(_, _, _, detail)| detail.as_deref()
                == Some("Den Bruttobetrag lesen der Code und das Modell gleich."))
    );
}

#[test]
fn undo_lets_the_document_wait_and_it_is_not_filed_again() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = good_invoice(conn, 1, "R-1");
    decide(conn, id, testing::t0()).unwrap();
    assert!(undo(conn, id, testing::t0()).unwrap());
    assert!(
        !undo(conn, id, testing::t0()).unwrap(),
        "nothing left to undo"
    );
    let state: String = conn
        .query_row("SELECT state FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(state, "waiting");
    let again = decide(conn, id, testing::t0()).unwrap();
    assert_eq!(failed(&again), [UNDONE]);
    assert_eq!(shown(conn, id).unwrap().rule, None);
}

#[test]
fn a_statement_waits_until_its_balance_holds_and_an_unclear_kind_waits() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let statement = document(conn, 1, Kind::Statement);
    let verdict = decide(conn, statement, testing::t0()).unwrap();
    assert_eq!(
        failed(&verdict),
        [BALANCE],
        "no bookings read, an unknown layout"
    );
    let account = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
         VALUES (?1, ?2, 'A', '2026-01-31', '2026-02-28', 10000, 7000, -3000, 'x')",
        params![statement, account],
    )
    .unwrap();
    assert_eq!(
        decide(conn, statement, testing::t0()).unwrap().rule,
        Some(RULE_CHECKED)
    );
    conn.execute("UPDATE statements SET closing_cents = 7001", [])
        .unwrap();
    let verdict = decide(conn, statement, testing::t0()).unwrap();
    assert_eq!(failed(&verdict), [BALANCE]);
    assert!(
        verdict
            .outcomes
            .iter()
            .any(|outcome| outcome.detail.contains("gedruckt ist 70,01 €"))
    );
    let other = document(conn, 2, Kind::Other);
    let verdict = decide(conn, other, testing::t0()).unwrap();
    assert_eq!(failed(&verdict), [KIND]);
}

#[test]
fn the_statements_filed_in_stage_2_are_checked_again() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let statement = document(conn, 1, Kind::Statement);
    conn.execute(
        "INSERT INTO decisions (document_id, rule, inputs, change, undo, decided_at) VALUES (?1, ?2, '{}', '{}', '{}', 'x')",
        params![statement, RULE_STATEMENT],
    )
    .unwrap();
    conn.execute(
        "UPDATE documents SET state = 'filed' WHERE id = ?1",
        [statement],
    )
    .unwrap();
    assert_eq!(supersede_statement_rule(conn, testing::t0()).unwrap(), 1);
    assert_eq!(supersede_statement_rule(conn, testing::t0()).unwrap(), 0);
    let state: String = conn
        .query_row(
            "SELECT state FROM documents WHERE id = ?1",
            [statement],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(state, "open");
    let verdict = judge(conn, statement).unwrap();
    assert!(
        !failed(&verdict).contains(&UNDONE),
        "a superseded rule is no undo of the owner"
    );
}

#[test]
fn every_check_can_fail() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();

    let missing = document(conn, 1, Kind::Invoice);
    assert!(failed(&judge(conn, missing).unwrap()).contains(&PRESENT));

    let alone = document(conn, 2, Kind::Invoice);
    value(conn, alone, "code:3", "gross", "11,90", "1190", true);
    assert!(
        failed(&judge(conn, alone).unwrap()).contains(&AGREE),
        "one reader is not enough"
    );

    let differ = good_invoice(conn, 3, "R-3");
    value(
        conn,
        differ,
        "image:beispiel",
        "gross",
        "17,90",
        "1790",
        false,
    );
    assert!(failed(&judge(conn, differ).unwrap()).contains(&AGREE));

    let image = document(conn, 4, Kind::Invoice);
    for reader in ["image:beispiel", "image:other"] {
        value(conn, image, reader, "gross", "11,90", "1190", false);
    }
    assert!(failed(&judge(conn, image).unwrap()).contains(&SOURCE));

    let sum = good_invoice(conn, 5, "R-5");
    conn.execute(
        "UPDATE field_values SET value = '200' WHERE document_id = ?1 AND field = 'vat'",
        [sum],
    )
    .unwrap();
    assert!(failed(&judge(conn, sum).unwrap()).contains(&SUM));

    let first = good_invoice(conn, 6, "R-6");
    let second = good_invoice(conn, 7, "R-6");
    assert!(failed(&judge(conn, second).unwrap()).contains(&DUPLICATE));
    assert!(
        failed(&judge(conn, first).unwrap()).contains(&DUPLICATE),
        "both wait, the owner decides"
    );

    let payslip = document(conn, 8, Kind::Payslip);
    for reader in ["code:3", "model:beispiel"] {
        value(conn, payslip, reader, "brutto", "4.000,00", "400000", true);
        value(conn, payslip, reader, "netto", "2.600,00", "260000", true);
    }
    value(
        conn,
        payslip,
        "code:3",
        "lohnsteuer",
        "520,00",
        "52000",
        true,
    );
    value(
        conn,
        payslip,
        "code:3",
        "employer",
        "Muster AG",
        "Muster AG",
        true,
    );
    value(
        conn,
        payslip,
        "code:3",
        "period",
        "März 2026",
        "2026-03",
        true,
    );
    assert_eq!(failed(&judge(conn, payslip).unwrap()), [SUM]);
}

proptest! {
    #[test]
    fn an_invoice_adds_up_exactly_when_net_plus_vat_is_gross(net in 0_i64..10_000_000, rate in prop::sample::select(vec![0_u32, 7, 19]), off in -3_i64..=3) {
        let vat = (net * i64::from(rate) + 50) / 100;
        let gross = Cents::new(net + vat + off);
        let outcome = invoice_sum(Some(Cents::new(net)), Some(Cents::new(vat)), gross, Some(rate));
        prop_assert_eq!(outcome.passed, off == 0, "{}", outcome.detail);
    }

    #[test]
    fn a_vat_off_by_more_than_a_cent_fails_the_rate(net in 100_i64..10_000_000, off in 2_i64..1000) {
        let vat = (net * 19 + 50) / 100 + off;
        let outcome = invoice_sum(Some(Cents::new(net)), Some(Cents::new(vat)), Cents::new(net + vat), Some(19));
        prop_assert!(!outcome.passed);
    }

    #[test]
    fn a_payslip_adds_up_exactly_when_brutto_minus_deductions_is_netto(
        brutto in 0_i64..100_000_000,
        deductions in prop::collection::vec(0_i64..1_000_000, 0..7),
        off in -2_i64..=2,
    ) {
        let total: i64 = deductions.iter().sum();
        let netto = Cents::new(brutto - total + off);
        let cents: Vec<Cents> = deductions.into_iter().map(Cents::new).collect();
        prop_assert_eq!(payslip_sum(Cents::new(brutto), &cents, netto).passed, off == 0);
    }
}

#[test]
fn a_filed_document_is_named_by_its_template_and_the_owners_name_stays() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let id = good_invoice(conn, 1, "R-1");
    value(
        conn,
        id,
        "code:3",
        "invoice_date",
        "20.11.2026",
        "2026-11-20",
        true,
    );
    decide(conn, id, testing::t0()).unwrap();
    let name = |conn: &Connection| -> Option<String> {
        conn.query_row("SELECT name FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap()
    };
    assert_eq!(
        name(conn).as_deref(),
        Some("2026-11-20_Beispiel Werkstatt_Rechnung R-1")
    );
    crate::naming::rename(conn, id, "Werkstatt November").unwrap();
    decide(conn, id, testing::t0()).unwrap();
    assert_eq!(
        name(conn).as_deref(),
        Some("Werkstatt November"),
        "a template never writes over it"
    );
    crate::naming::rename(conn, id, "  ").unwrap();
    assert_eq!(
        name(conn).as_deref(),
        Some("2026-11-20_Beispiel Werkstatt_Rechnung R-1"),
        "empty gives it back to the template"
    );
}

#[test]
fn a_net_equal_to_the_gross_without_tax_adds_up() {
    let gross = Cents::new(1200);
    let same = invoice_sum(Some(gross), None, gross, None);
    assert!(same.passed, "{}", same.detail);
    assert_eq!(
        same.detail,
        "Keine Steuer ausgewiesen, Netto und Brutto sind gleich."
    );
    assert!(
        !invoice_sum(Some(Cents::new(1000)), None, gross, None).passed,
        "a net below the gross needs its tax"
    );
    assert!(!invoice_sum(None, Some(Cents::new(190)), gross, None).passed);
}

#[test]
fn a_receipt_waiting_only_for_a_tax_is_filed_at_start_and_a_held_one_is_left() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let receipt = |number: u8| {
        let id = document(conn, number, Kind::Receipt);
        for reader in ["code:3", "model:beispiel"] {
            value(conn, id, reader, "gross", "12,00", "1200", true);
        }
        value(conn, id, "model:beispiel", "net", "12,00", "1200", true);
        value(
            conn,
            id,
            "model:beispiel",
            "sender",
            "Beispiel Verein",
            "Beispiel Verein",
            true,
        );
        value(
            conn,
            id,
            "code:3",
            "sender",
            "Beispiel Verein",
            "Beispiel Verein",
            true,
        );
        let day = format!("2026-11-{:02}", number);
        value(conn, id, "code:3", "invoice_date", &day, &day, true);
        // As the rule before #31 judged it.
        conn.execute(
            "INSERT INTO field_checks (document_id, field, check_id, passed, detail, checked_at) VALUES (?1, 'gross', ?2, 0, 'Netto oder Steuer fehlt, die Summe lässt sich nicht prüfen.', 'x')",
            params![id, SUM],
        )
        .unwrap();
        conn.execute("UPDATE documents SET state = 'waiting' WHERE id = ?1", [id])
            .unwrap();
        id
    };
    let open = receipt(1);
    let held = receipt(2);
    value(conn, held, "owner", "hold", "1", "1", false);
    let before = judge(conn, open).unwrap();
    assert!(before.filed(), "{:?}", before.outcomes);
    assert_eq!(recheck_missing_tax(conn, testing::t0()).unwrap(), 1);
    let state = |id: i64| -> String {
        conn.query_row("SELECT state FROM documents WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap()
    };
    assert_eq!(
        (state(open).as_str(), state(held).as_str()),
        ("filed", "waiting")
    );
    assert_eq!(recheck_missing_tax(conn, testing::t0()).unwrap(), 0, "once");
}

#[test]
fn a_sum_read_by_code_that_adds_up_outweighs_a_model_that_reads_otherwise() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let slip = |number: u8, lohnsteuer: &str, cents: &str| {
        let payslip = document(conn, number, Kind::Payslip);
        for (field, printed, stored) in [
            ("brutto", "4.000,00", "400000"),
            ("lohnsteuer", lohnsteuer, cents),
            ("netto", "3.480,00", "348000"),
            ("employer", "Muster AG", "Muster AG"),
            (
                "period",
                "03.26",
                if number == 1 { "2026-03" } else { "2026-04" },
            ),
        ] {
            value(conn, payslip, "code:7", field, printed, stored, true);
        }
        // The small model reads an estimate of the Netto and the sum of the year as the Brutto.
        value(conn, payslip, "model:klein", "netto", "57,05", "5705", true);
        value(
            conn,
            payslip,
            "model:klein",
            "brutto",
            "9.482,30",
            "948230",
            true,
        );
        payslip
    };
    let adds_up = slip(1, "520,00", "52000");
    assert_eq!(
        failed(&judge(conn, adds_up).unwrap()),
        Vec::<&str>::new(),
        "the sum proves the code"
    );
    let off = slip(2, "500,00", "50000");
    let failing = failed(&judge(conn, off).unwrap());
    assert!(
        failing.contains(&SUM) && failing.contains(&AGREE),
        "without the sum the model's word still counts: {failing:?}"
    );
}

#[test]
fn a_deduction_only_the_model_gives_beside_the_codes_sum_is_not_counted_and_taken_away_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let payslip = document(conn, 1, Kind::Payslip);
    for (field, printed, stored) in [
        ("brutto", "1.500,00", "150000"),
        ("lohnsteuer", "100,00-", "10000"),
        ("netto", "1.400,00", "140000"),
        ("employer", "Muster AG", "Muster AG"),
        ("period", "03.26", "2026-03"),
    ] {
        value(conn, payslip, "code:8", field, printed, stored, true);
    }
    // The small model reads the sum of the year's wage tax as a surcharge the slip does not print.
    value(
        conn,
        payslip,
        "model:klein",
        "solidaritaetszuschlag",
        "1.200,00",
        "120000",
        true,
    );
    assert!(payslip_adds_up_by_code(conn, payslip).unwrap());
    assert_eq!(
        failed(&judge(conn, payslip).unwrap()),
        Vec::<&str>::new(),
        "the code's sum counts"
    );
    conn.execute(
        "UPDATE documents SET state = 'waiting' WHERE id = ?1",
        [payslip],
    )
    .unwrap();
    assert_eq!(recheck_payslips_once(conn).unwrap(), 1);
    let left: i64 = conn
        .query_row("SELECT count(*) FROM field_values WHERE document_id = ?1 AND field = 'solidaritaetszuschlag'", [payslip], |row| row.get(0))
        .unwrap();
    assert_eq!(left, 0, "the guess is taken away");
    assert_eq!(recheck_payslips_once(conn).unwrap(), 0, "once");
}

#[test]
fn a_tax_with_its_rate_and_no_tax_beside_a_table_of_rates_add_up() {
    use crate::money::Cents;
    // #113: the net was not read, the tax with its rate makes the gross.
    assert!(
        invoice_sum(
            None,
            Some(Cents::new(21_454)),
            Cents::new(134_370),
            Some(19)
        )
        .passed
    );
    assert!(
        !invoice_sum(
            None,
            Some(Cents::new(20_000)),
            Cents::new(134_370),
            Some(19)
        )
        .passed
    );
    // No tax computed, a rate of a table of rates beside it.
    assert!(
        invoice_sum(
            Some(Cents::new(20_880)),
            Some(Cents::ZERO),
            Cents::new(20_880),
            Some(7)
        )
        .passed
    );
}

/// The lines of one page of a document, as the stage `text` stored them.
fn lines(conn: &Connection, document: i64, texts: &[&str]) {
    conn.execute(
        "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
        [document],
    )
    .unwrap();
    for (at, text) in texts.iter().enumerate() {
        conn.execute(
            "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, 1, ?2, ?3, 0, 0, 1, 1)",
            params![document, i64::try_from(at).unwrap() + 1, text],
        )
        .unwrap();
    }
}

#[test]
fn a_tax_and_a_net_of_zero_the_model_made_up_are_no_part_of_the_sum() {
    // Invented, in the shape of a PayPal mail of 2026-12-02 (#152): paid part from the bank, part
    // from the balance, the model took the first part for the tax and "Zwischensumme 0,00" for the net.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let id = document(conn, 1, Kind::Receipt);
    lines(
        conn,
        id,
        &[
            "Sie haben 50,00 € EUR an Beispiel Hof gezahlt",
            "Zwischensumme 0,00 € EUR",
            "Gesamtbetrag 50,00 € EUR",
            "40,00 € EUR",
            "10,00 € EUR",
        ],
    );
    for reader in ["code:11", "model:beispiel"] {
        value(conn, id, reader, "gross", "50,00", "5000", true);
    }
    value(conn, id, "model:beispiel", "vat", "40,00", "4000", true);
    value(conn, id, "model:beispiel", "net", "0,00", "0", true);
    let verdict = judge(conn, id).unwrap();
    assert!(!failed(&verdict).contains(&SUM), "{:?}", verdict.outcomes);

    // A document that names a tax keeps the model's tax in its sum.
    let taxed = document(conn, 2, Kind::Receipt);
    lines(
        conn,
        taxed,
        &["Gesamtbetrag 50,00 €", "enthaltene MwSt. 40,00 €"],
    );
    for reader in ["code:11", "model:beispiel"] {
        value(conn, taxed, reader, "gross", "50,00", "5000", true);
    }
    value(conn, taxed, "model:beispiel", "vat", "40,00", "4000", true);
    assert!(failed(&judge(conn, taxed).unwrap()).contains(&SUM));
}

#[test]
fn the_rate_of_another_reader_never_judges_a_tax_beside_its_net() {
    // A till's table of rates (#152): code read the total row, the model the rate of one row.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let id = document(conn, 1, Kind::Receipt);
    lines(
        conn,
        id,
        &[
            "Steuer % Netto Steuer Brutto",
            "Gesamtbetrag 37,00 3,10 40,10",
        ],
    );
    for reader in ["code:11", "model:beispiel"] {
        value(conn, id, reader, "gross", "40,10", "4010", true);
    }
    value(conn, id, "code:11", "net", "37,00", "3700", true);
    value(conn, id, "code:11", "vat", "3,10", "310", true);
    value(conn, id, "model:beispiel", "vat_rate", "19,0%", "19", true);
    let verdict = judge(conn, id).unwrap();
    assert!(!failed(&verdict).contains(&SUM), "{:?}", verdict.outcomes);

    // The code's own rate still judges its tax.
    value(conn, id, "code:11", "vat_rate", "19 %", "19", true);
    assert!(failed(&judge(conn, id).unwrap()).contains(&SUM));
}

#[test]
fn a_model_that_took_the_codes_tax_for_the_gross_is_overruled_by_the_codes_own_tax() {
    // Invented, in the shape of seven subscription mails of #153.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let mail = |number: u8, model_gross: (&str, &str)| {
        let id = document(conn, number, Kind::Invoice);
        value(conn, id, "code:12", "gross", "4,99", "499", true);
        value(conn, id, "code:12", "vat", "0,80", "80", true);
        value(conn, id, "code:12", "vat_rate", "19 %", "19", true);
        value(
            conn,
            id,
            "model:beispiel",
            "gross",
            model_gross.0,
            model_gross.1,
            true,
        );
        value(conn, id, "model:beispiel", "net", "4,99", "499", true);
        id
    };
    let tax = mail(1, ("0,80", "80"));
    let verdict = judge(conn, tax).unwrap();
    assert!(!failed(&verdict).contains(&AGREE), "{:?}", verdict.outcomes);
    assert!(
        !failed(&verdict).contains(&SUM),
        "a net equal to the gross beside a tax is none"
    );
    let other = mail(2, ("3,00", "300"));
    assert!(
        failed(&judge(conn, other).unwrap()).contains(&AGREE),
        "any other reading still holds it"
    );
}

#[test]
fn a_gross_only_code_read_counts_twice_when_a_line_of_the_gross_prints_it_again() {
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let twice = document(conn, 1, Kind::Receipt);
    lines(
        conn,
        twice,
        &[
            "Sie haben eine Zahlung über 2,00 € EUR an Beispiel Verein gesendet",
            "Zwischensumme 2,00 € EUR",
            "Summe 2,00 € EUR",
        ],
    );
    value(conn, twice, "code:12", "gross", "2,00", "200", true);
    let verdict = judge(conn, twice).unwrap();
    assert!(!failed(&verdict).contains(&AGREE), "{:?}", verdict.outcomes);
    let once = document(conn, 2, Kind::Receipt);
    lines(
        conn,
        once,
        &[
            "Sie haben eine Zahlung über 2,00 € EUR an Beispiel Verein gesendet",
            "Zahlung 2,00 € EUR",
        ],
    );
    value(conn, once, "code:12", "gross", "2,00", "200", true);
    assert!(failed(&judge(conn, once).unwrap()).contains(&AGREE));
}

#[test]
fn a_tax_included_without_its_rate_adds_up_at_a_german_rate() {
    use crate::money::Cents;
    // Invented, in the shape of #155: "(enthält MwSt. in Höhe von 0,96 €)".
    let included = invoice_sum(None, Some(Cents::new(96)), Cents::new(599), None);
    assert!(included.passed, "{}", included.detail);
    assert!(included.detail.contains("19 %"));
    assert!(
        invoice_sum(None, Some(Cents::new(39)), Cents::new(599), None).passed,
        "7 %"
    );
    assert!(!invoice_sum(None, Some(Cents::new(150)), Cents::new(599), None).passed);
}

#[test]
fn a_net_equal_to_the_tax_is_none() {
    // Invented, in the shape of #155: the model's net is the code's tax.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let id = document(conn, 1, Kind::Receipt);
    lines(
        conn,
        id,
        &["Gesamt: 14,99 €", "(enthält MwSt. in Höhe von 2,39 €)"],
    );
    for reader in ["code:14", "model:beispiel"] {
        value(conn, id, reader, "gross", "14,99", "1499", true);
    }
    value(conn, id, "code:14", "vat", "2,39", "239", true);
    value(conn, id, "model:beispiel", "net", "2,39", "239", true);
    let verdict = judge(conn, id).unwrap();
    assert!(!failed(&verdict).contains(&SUM), "{:?}", verdict.outcomes);
}

#[test]
fn net_tax_and_rate_the_code_read_on_their_lines_prove_its_gross() {
    // Invented, in the shape of #155: no model read a gross, the code read all three and the rate.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let id = document(conn, 1, Kind::Invoice);
    value(conn, id, "code:14", "gross", "€95.20", "9520", true);
    value(conn, id, "code:14", "net", "€80.00", "8000", true);
    value(conn, id, "code:14", "vat", "€15.20", "1520", true);
    value(conn, id, "code:14", "vat_rate", "19%", "19", true);
    let verdict = judge(conn, id).unwrap();
    assert!(!failed(&verdict).contains(&AGREE), "{:?}", verdict.outcomes);
    let no_net = document(conn, 2, Kind::Invoice);
    value(conn, no_net, "code:14", "gross", "€95.20", "9520", true);
    value(conn, no_net, "code:14", "vat", "€15.20", "1520", true);
    value(conn, no_net, "code:14", "vat_rate", "19%", "19", true);
    assert!(
        failed(&judge(conn, no_net).unwrap()).contains(&AGREE),
        "a tax alone proves no gross"
    );
}

/// What makes a document no double and gives it its date: a sender and a number, as code read them.
fn named(conn: &Connection, document: i64, number: &str) {
    value(
        conn,
        document,
        "code:17",
        "sender",
        "Beispiel Versand",
        "Beispiel Versand",
        true,
    );
    value(
        conn,
        document,
        "code:17",
        "invoice_number",
        number,
        number,
        true,
    );
}

#[test]
fn a_gross_only_the_model_or_the_image_read_is_sure_at_a_total_word_of_the_text() {
    // #170 Required 4, invented: no code read the gross, but the text prints it in a line of the gross.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let by_model = |number: u8, texts: &[&str]| {
        let id = document(conn, number, Kind::Receipt);
        lines(conn, id, texts);
        value(conn, id, "model:beispiel", "gross", "12,50", "1250", true);
        named(conn, id, &format!("B-{number}"));
        id
    };
    let at_a_total = by_model(1, &["Beispiel Versand", "Zahlbetrag 12,50 €"]);
    let verdict = judge(conn, at_a_total).unwrap();
    assert_eq!(
        failed(&verdict),
        Vec::<&str>::new(),
        "{:?}",
        verdict.outcomes
    );
    assert!(verdict.outcomes.iter().any(|outcome| {
        outcome.check == AGREE
            && outcome.detail
                == "Den Bruttobetrag hat nur das Modell gelesen, ein zweiter Leser fehlt. Er steht im Text in einer Zeile des Bruttobetrags."
    }));
    // The line of an item, the line of the net and a text without the amount prove nothing.
    for (number, texts) in [
        (2, ["Beispiel Versand", "1 Artikel 12,50 €"]),
        (3, ["Beispiel Versand", "Summe netto 12,50 €"]),
        (4, ["Beispiel Versand", "Zahlbetrag 21,50 €"]),
    ] {
        let id = by_model(number, &texts);
        assert_eq!(failed(&judge(conn, id).unwrap()), [AGREE], "{texts:?}");
    }
    // Two readings that differ still hold the document, whatever the text prints.
    let differing = by_model(5, &["Beispiel Versand", "Zahlbetrag 12,50 €"]);
    value(
        conn,
        differing,
        "image:beispiel",
        "gross",
        "12,80",
        "1280",
        false,
    );
    assert!(failed(&judge(conn, differing).unwrap()).contains(&AGREE));

    // Only the page image read it, and the text layer set its letters and figures apart.
    let by_image = |number: u8, texts: &[&str]| {
        let id = document(conn, number, Kind::Invoice);
        lines(conn, id, texts);
        value(
            conn,
            id,
            "image:beispiel",
            "gross",
            "278,50",
            "27850",
            false,
        );
        named(conn, id, &format!("B-{number}"));
        id
    };
    let split = by_image(
        6,
        &[
            "Beispiel Lampe  1  278 50  € 1 9  %  278 50  €",
            "S u m m e  i n kl .  USt  278 50  €",
        ],
    );
    let verdict = judge(conn, split).unwrap();
    assert_eq!(
        failed(&verdict),
        Vec::<&str>::new(),
        "{:?}",
        verdict.outcomes
    );
    // The figures inside a larger number, and the line of the net, are not it.
    for (number, text) in [
        (7, "S u m m e  i n kl .  USt  1 278 50  €"),
        (8, "S u m m e  oh n e  USt  278 50  €"),
        (9, "Beispiel Lampe  1  278 50  €"),
    ] {
        let id = by_image(number, &[text]);
        let failing = failed(&judge(conn, id).unwrap());
        assert!(
            failing.contains(&SOURCE) && failing.contains(&AGREE),
            "{text}: {failing:?}"
        );
    }
}

#[test]
fn a_sure_gross_is_not_held_for_a_net_or_a_tax_that_is_missing() {
    // #170 Required 4, invented: a voucher whose table prints a net and a tax of zero.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let sure = |number: u8, gross: (&str, &str)| {
        let id = document(conn, number, Kind::Invoice);
        for reader in ["code:17", "model:beispiel"] {
            value(conn, id, reader, "gross", gross.0, gross.1, true);
        }
        named(conn, id, &format!("R-{number}"));
        id
    };
    let voucher = sure(1, ("45,00", "4500"));
    value(conn, voucher, "code:17", "net", "0,00", "0", true);
    value(conn, voucher, "code:17", "vat", "0,00", "0", true);
    value(conn, voucher, "code:17", "vat_rate", "0 %", "0", true);
    let verdict = judge(conn, voucher).unwrap();
    assert_eq!(
        failed(&verdict),
        Vec::<&str>::new(),
        "{:?}",
        verdict.outcomes
    );
    assert!(verdict.outcomes.iter().any(|outcome| {
        outcome.check == SUM
            && outcome.detail == "Netto oder Steuer fehlt, es zählt der sichere Bruttobetrag."
    }));
    // A net without its tax.
    let net_only = sure(2, ("119,00", "11900"));
    value(conn, net_only, "code:17", "net", "100,00", "10000", true);
    assert!(judge(conn, net_only).unwrap().filed());

    // A tax that is there and does not fit still holds the document, and so does a sum that does not add up.
    let wrong_tax = sure(3, ("50,00", "5000"));
    value(conn, wrong_tax, "code:17", "vat", "40,00", "4000", true);
    assert_eq!(failed(&judge(conn, wrong_tax).unwrap()), [SUM]);
    let wrong_sum = sure(4, ("119,00", "11900"));
    value(conn, wrong_sum, "code:17", "net", "100,00", "10000", true);
    value(conn, wrong_sum, "code:17", "vat", "20,00", "2000", true);
    assert_eq!(failed(&judge(conn, wrong_sum).unwrap()), [SUM]);
    // A gross that is not sure is helped by nothing: the net alone leaves the sum open.
    let unsure = document(conn, 5, Kind::Invoice);
    value(
        conn,
        unsure,
        "model:beispiel",
        "gross",
        "119,00",
        "11900",
        true,
    );
    value(conn, unsure, "code:17", "net", "100,00", "10000", true);
    named(conn, unsure, "R-5");
    let failing = failed(&judge(conn, unsure).unwrap());
    assert!(
        failing.contains(&AGREE) && failing.contains(&SUM),
        "{failing:?}"
    );
}

#[test]
fn a_mail_that_prints_no_amount_is_filed_without_a_gross() {
    // #170 Required 4, invented: a mail that tells of an invoice in a portal, taken for an invoice by the model.
    let dir = tempfile::tempdir().unwrap();
    let archive = ready(dir.path());
    let conn = archive.connection();
    let mail = |number: u8, last: &str, file_type: &str| {
        let id = document(conn, number, Kind::Invoice);
        conn.execute(
            "UPDATE documents SET file_type = ?2 WHERE id = ?1",
            params![id, file_type],
        )
        .unwrap();
        lines(
            conn,
            id,
            &[
                "Von: Beispiel Praxis <service@example.com>",
                "Datum: 09.02.2026 08:30",
                "Betreff: Ihre Rechnung 4711",
                "Ihre Rechnung liegt im Portal für Sie bereit.",
                last,
            ],
        );
        id
    };
    let told = mail(1, "Freundliche Grüße", "mail");
    let verdict = decide(conn, told, testing::t0()).unwrap();
    assert_eq!(
        failed(&verdict),
        Vec::<&str>::new(),
        "{:?}",
        verdict.outcomes
    );
    assert_eq!(verdict.rule, Some(RULE_CHECKED));
    assert!(verdict.outcomes.iter().any(|outcome| {
        outcome.check == PRESENT
            && outcome.detail == "Die Mail nennt keinen Betrag, abgelegt ohne Bruttobetrag."
    }));
    assert!(
        verdict
            .outcomes
            .iter()
            .any(|outcome| outcome.check == DUPLICATE
                && outcome.detail == "Ohne Betrag zählt kein Geld doppelt.")
    );
    // A mail that names money no reader could read still waits: an amount, a sign, a currency.
    for (number, last) in [
        (2, "Zu zahlen sind 49,90"),
        (3, "Bitte überweisen Sie 50 €"),
        (4, "Price / Preis 450 Kč"),
    ] {
        let failing = failed(&judge(conn, mail(number, last, "mail")).unwrap());
        assert!(
            failing.contains(&PRESENT) && failing.contains(&DUPLICATE),
            "{last}: {failing:?}"
        );
    }
    // So does a PDF: its amount may stand in a picture.
    let failing = failed(&judge(conn, mail(5, "Freundliche Grüße", "pdf")).unwrap());
    assert!(failing.contains(&PRESENT), "{failing:?}");
}
