use rusqlite::params;
use serde_json::json;

use super::*;
use crate::chat::tests::{Scripted, asked, today};
use crate::chat::{Answer, Asking, NO_SURE_NUMBERS, answer, read_only};
use crate::evaluations::{self, Side};
use crate::testing;
use crate::testing::ready_at;

/// Bookings by amount, account, category and direction, with words or without.
mod booked;
/// What a model asks in other words than the archive has.
mod loosely;
/// Periods from a month to a month.
mod span;

const GIRO: &str = "DE89370400440532013000";
const STROM: &str = "Testkategorie Strom";

/// An archive of two years: a category of electricity in both, a salary, a market without a category. Answers the
/// archive and a connection that cannot write.
fn two_years(dir: &std::path::Path) -> (crate::archive::Archive, Connection) {
    let ready = ready_at(dir);
    let conn = ready.connection();
    conn.execute(
        "INSERT INTO categories (name, direction, position) VALUES (?1, 'out', 99)",
        [STROM],
    )
    .unwrap();
    let strom = conn.last_insert_rowid();
    book(
        conn,
        &[
            ("2025-03-05", -10_000, "Testhaus Energie", Some(strom)),
            ("2026-01-10", -20_000, "Testhaus Energie", Some(strom)),
            ("2026-02-10", -25_000, "Testhaus Energie", Some(strom)),
            ("2026-03-10", -5_000, "Beispiel Markt", None),
            ("2026-03-12", -7_500, "Beispiel Markt", None),
            ("2026-01-28", 300_000, "Beispiel Arbeitgeber", None),
            ("2026-02-28", 300_000, "Beispiel Arbeitgeber", None),
            ("2026-03-28", 310_000, "Beispiel Arbeitgeber", None),
        ],
    );
    let path = ready.path().to_path_buf();
    (ready, read_only(&path).unwrap())
}

/// Books each of day, cents, other side and category on the account `GIRO`, with the other side as its party.
fn book(conn: &Connection, bookings: &[(&str, i64, &str, Option<i64>)]) {
    let account = crate::statements::account_of(conn, GIRO, None, testing::t0()).unwrap();
    for (day, cents, other, category) in bookings {
        let party = crate::parties::party_of(conn, other, None, testing::t0()).unwrap();
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id, category_id) VALUES (?1, 0, ?2, ?3, 'Buchung', ?4, 'Test', ?5, ?6)",
            params![account, day, cents, other, party, category],
        )
        .unwrap();
    }
}

fn step(tool: &str) -> Step {
    Step {
        tool: Some(tool.into()),
        ..Step::default()
    }
}

fn written(cents: i64) -> String {
    without_sign(&Cents::new(cents).to_string())
}

fn holds(found: &LookedUp, cents: i64) -> bool {
    found.amounts.contains(&written(cents))
}

#[test]
fn a_comparison_of_two_years_gives_both_figures_their_difference_and_the_change() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            other_year: Some(2025),
            ..step("vergleich")
        },
        today(),
    )
    .unwrap();
    let spent = |year| {
        evaluations::year(&conn, year)
            .unwrap()
            .total(Side::Spending)
            .cents
    };
    let (this, before) = (spent(2026), spent(2025));
    assert_eq!((this, before), (57_500, 10_000));
    for cents in [this, before, this - before] {
        assert!(holds(&found, cents), "{cents} in {:?}", found.lines);
    }
    let line = found
        .lines
        .iter()
        .find(|line| line.starts_with("Ausgaben"))
        .unwrap();
    assert!(line.contains("Veränderung +475,0 %"), "{line}");
    assert!(!found.empty);
}

#[test]
fn a_comparison_of_a_category_named_loosely_compares_its_two_years_and_makes_both_aufstellungen() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            query: Some("STROM".into()),
            year: Some(2026),
            ..step("vergleich")
        },
        today(),
    )
    .unwrap();
    for cents in [45_000, 10_000, 35_000] {
        assert!(holds(&found, cents), "{cents} in {:?}", found.lines);
    }
    let years: Vec<Option<i32>> = found.over_bookings.iter().map(|asked| asked.year).collect();
    assert_eq!(years, [Some(2026), Some(2025)]);
    assert!(found.over_bookings.iter().all(|asked| asked.query == STROM));
}

#[test]
fn two_months_of_one_year_are_compared_without_a_second_year() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            month: Some(3),
            other_month: Some(2),
            ..step("vergleich")
        },
        today(),
    )
    .unwrap();
    let months = evaluations::year(&conn, 2026).unwrap().spending;
    let (march, february) = (months[2].cents, months[1].cents);
    assert_eq!((march, february), (12_500, 25_000));
    assert!(holds(&found, february - march));
    assert!(
        found
            .lines
            .iter()
            .any(|line| line.contains("März 2026") && line.contains("Februar 2026"))
    );
}

#[test]
fn the_course_of_a_year_names_each_month_and_its_highest_lowest_and_mean() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            ..step("verlauf")
        },
        today(),
    )
    .unwrap();
    let year = evaluations::year(&conn, 2026).unwrap();
    for month in &year.spending[0..3] {
        assert!(holds(&found, month.cents));
    }
    let spending = found
        .lines
        .iter()
        .find(|line| line.starts_with("Ausgaben 2026"))
        .unwrap();
    assert!(
        spending.contains("am meisten Februar 2026 mit 250,00 €")
            && spending.contains("am wenigsten März 2026 mit 125,00 €"),
        "{spending}"
    );
    // 575,00 € over the three months from January to March.
    assert!(
        spending.contains("im Mittel 191,66 € je Monat"),
        "{spending}"
    );
    assert!(
        found
            .lines
            .iter()
            .any(|line| line.starts_with("Januar 2026:"))
    );
    assert!(!found.lines.iter().any(|line| line.contains("01/2026")));
}

#[test]
fn the_course_of_a_category_and_its_aufstellung_agree_to_the_cent() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            query: Some("Strom".into()),
            year: Some(2026),
            ..step("verlauf")
        },
        today(),
    )
    .unwrap();
    let asked = found.over_bookings.first().unwrap();
    let made = crate::commands::breakdown::of(&conn, asked)
        .unwrap()
        .unwrap();
    let months: Vec<String> = made.months.iter().map(|month| month.text.clone()).collect();
    assert_eq!(months, ["200,00 €", "250,00 €"]);
    for text in months.iter().chain([&made.sum_text, &made.mean_text]) {
        assert!(
            found.amounts.contains(&without_sign(text)),
            "{text} in {:?}",
            found.lines
        );
    }
    let summary = found.lines.last().unwrap();
    assert!(
        summary.contains(&format!("zusammen {}", made.sum_text)),
        "{summary}"
    );
    assert!(
        summary.contains(made.highest.as_deref().unwrap()),
        "{summary}"
    );
    assert!(
        summary.contains(made.lowest.as_deref().unwrap()),
        "{summary}"
    );
    assert!(
        summary.contains(&format!("im Mittel {}", made.mean_text)),
        "{summary}"
    );
}

#[test]
fn the_largest_bookings_come_largest_first_with_their_sources_and_how_many_more() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            what: Some("buchungen".into()),
            year: Some(2026),
            count: Some(2),
            ..step("groesste")
        },
        today(),
    )
    .unwrap();
    assert!(
        found.lines[1].starts_with("1. 2026-02-10 Testhaus Energie: -250,00 €"),
        "{:?}",
        found.lines
    );
    assert!(found.lines[2].starts_with("2. 2026-01-10 Testhaus Energie: -200,00 €"));
    assert_eq!(found.lines.last().unwrap(), "… und 2 weitere");
    assert_eq!(found.sources.len(), 2);
}

#[test]
fn the_largest_categories_name_their_share_of_the_spending() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            what: Some("kategorien".into()),
            year: Some(2026),
            ..step("groesste")
        },
        today(),
    )
    .unwrap();
    // 450,00 € of 575,00 €.
    assert!(
        found.lines[1].starts_with(&format!("1. {STROM}: 450,00 €, 78,3 %")),
        "{:?}",
        found.lines
    );
}

#[test]
fn a_category_of_one_month_names_its_share_of_the_month() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            query: Some("strom".into()),
            year: Some(2026),
            month: Some(2),
            ..step("kategorie")
        },
        today(),
    )
    .unwrap();
    assert_eq!(
        found.lines,
        [format!(
            "Februar 2026 Ausgaben {STROM}: 250,00 € in 1 Buchungen, 100,0 % aller Ausgaben"
        )]
    );
}

#[test]
fn a_party_is_found_by_a_spelling_and_one_not_found_names_the_nearest() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let energy: i64 = ready
        .connection()
        .query_row(
            "SELECT id FROM parties WHERE name = 'Testhaus Energie'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    ready
        .connection()
        .execute(
            "INSERT INTO party_aliases (party_id, folded, spelling) VALUES (?1, 'stadtwerkexy', 'Stadtwerk XY')",
            [energy],
        )
        .unwrap();
    let by_spelling = lookup(
        &conn,
        &Step {
            query: Some("stadtwerk".into()),
            year: Some(2026),
            ..step("partei")
        },
        today(),
    )
    .unwrap();
    assert!(holds(&by_spelling, 45_000), "{:?}", by_spelling.lines);
    let near = lookup(
        &conn,
        &Step {
            query: Some("Testhausen".into()),
            year: Some(2026),
            ..step("partei")
        },
        today(),
    )
    .unwrap();
    assert!(near.empty);
    assert_eq!(
        near.lines,
        ["Kein passender Partner. Ähnliche Namen: Testhaus Energie"]
    );
}

#[test]
fn a_list_of_bookings_cut_to_its_bound_says_how_many_more_there_are() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let account =
        crate::statements::account_of(ready.connection(), GIRO, None, testing::t0()).unwrap();
    for day in 1..=12 {
        ready
            .connection()
            .execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, -100, 'Buchung', 'Kiosk', 'Zeitung')",
                params![account, format!("2026-04-{day:02}")],
            )
            .unwrap();
    }
    let found = lookup(
        &conn,
        &Step {
            query: Some("Zeitung".into()),
            year: Some(2026),
            ..step("buchungen")
        },
        today(),
    )
    .unwrap();
    assert_eq!(
        found.lines.first().unwrap(),
        "12 Buchungen 2026 mit „Zeitung“: Ausgaben 12,00 € in 12 Buchungen, erste am 01.04.2026, letzte am 12.04.2026"
    );
    assert_eq!(found.lines.last().unwrap(), "… und 2 weitere");
    assert_eq!(found.sources.len(), 10);
}

/// A payslip of December 2026 and an invoice paid by another person.
fn with_documents(conn: &Connection) -> (i64, i64) {
    let document = |number: u8, kind: &str, name: &str, lines: &[&str], values: &[(&str, &str)]| {
        conn.execute(
            "INSERT INTO documents (sha256, file_type, kind, original_name, name, size_bytes, source, imported_at, state)
             VALUES (?1, 'pdf', ?2, 'd.pdf', ?3, 1, 'dialog', 'x', 'filed')",
            params![format!("{number:064x}"), kind, name],
        )
        .unwrap();
        let id = conn.last_insert_rowid();
        conn.execute(
            "INSERT INTO pages (document_id, number, width, height) VALUES (?1, 1, 595.0, 842.0)",
            [id],
        )
        .unwrap();
        for (at, text) in lines.iter().enumerate() {
            conn.execute(
                "INSERT INTO page_lines (document_id, page, line, text, left, bottom, right, top) VALUES (?1, 1, ?2, ?3, 0, 0, 1, 1)",
                params![id, i64::try_from(at).unwrap() + 1, text],
            )
            .unwrap();
        }
        for (field, value) in values {
            conn.execute(
                "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 1, 700.0, 'x')",
                params![id, field, value],
            )
            .unwrap();
        }
        id
    };
    let payslip = document(
        1,
        "payslip",
        "2026-12_Beispiel Arbeitgeber_Gehaltsabrechnung",
        &["Gehaltsabrechnung Dezember 2026"],
        &[
            ("period", "2026-12"),
            ("brutto", "400000"),
            ("netto", "260000"),
        ],
    );
    let invoice = document(
        2,
        "invoice",
        "2026-05-04_Testwerkstatt_Rechnung",
        &[
            "Testwerkstatt Musterstadt",
            "Kündigungsfrist drei Monate",
            "Reparatur Fahrrad",
        ],
        &[
            ("sender", "Testwerkstatt"),
            ("gross", "11900"),
            ("invoice_date", "2026-05-04"),
        ],
    );
    crate::search::mend_all(conn).unwrap();
    (payslip, invoice)
}

#[test]
fn a_document_is_found_by_the_search_with_its_values_and_the_lines_holding_the_words() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let (_, invoice) = with_documents(ready.connection());
    let found = lookup(
        &conn,
        &Step {
            query: Some("Testwerkstatt Kündigungsfrist".into()),
            ..step("dokumente")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.sources, [Source::Document(invoice)]);
    assert!(
        found.lines.contains(&"  Bruttobetrag: 119,00 €".to_owned()),
        "{:?}",
        found.lines
    );
    assert!(
        found.lines.contains(&"  Datum: 04.05.2026".to_owned()),
        "{:?}",
        found.lines
    );
    assert!(
        found
            .lines
            .contains(&"  Zeile: Kündigungsfrist drei Monate".to_owned())
    );
    assert!(!found.lines.iter().any(|line| line.contains("Reparatur")));
    assert!(holds(&found, 11_900));
}

#[test]
fn the_payslip_of_one_month_gives_its_own_values_and_not_the_year() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let (payslip, _) = with_documents(ready.connection());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            month: Some(12),
            ..step("gehalt")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.lines[0], "Gehaltsabrechnung Dezember 2026:");
    assert!(
        found.lines.contains(&"  Netto: 2.600,00 €".to_owned()),
        "{:?}",
        found.lines
    );
    assert_eq!(found.sources, [Source::Document(payslip)]);
    let none = lookup(
        &conn,
        &Step {
            year: Some(2026),
            month: Some(11),
            ..step("gehalt")
        },
        today(),
    )
    .unwrap();
    assert!(none.empty);
}

#[test]
fn the_moves_between_own_accounts_are_listed_with_their_sum() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let writing = ready.connection();
    let giro = crate::statements::account_of(writing, GIRO, None, testing::t0()).unwrap();
    let savings =
        crate::statements::account_of(writing, "GB82WEST12345698765432", None, testing::t0())
            .unwrap();
    let mut halves = Vec::new();
    for (account, cents) in [(giro, -50_000), (savings, 50_000)] {
        writing
            .execute(
                "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, '2026-04-01', ?2, 'Umbuchung', 'Sparkonto', 'Sparen')",
                params![account, cents],
            )
            .unwrap();
        halves.push(writing.last_insert_rowid());
    }
    writing
        .execute(
            "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'test', '{}', 'x')",
            params![halves[0], halves[1]],
        )
        .unwrap();
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            ..step("umbuchungen")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.lines[0], "2026: 1 Umbuchungen, zusammen -500,00 €");
    assert_eq!(found.sources, [Source::Booking(halves[0])]);
    let spent = evaluations::year(&conn, 2026)
        .unwrap()
        .total(Side::Spending)
        .cents;
    assert_eq!(spent, 57_500, "a move is no spending");
}

#[test]
fn a_depot_is_told_with_its_value_and_what_was_paid_in() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let depot = crate::hand::create_account(
        ready.connection(),
        &crate::hand::account(
            "Fondsdepot",
            crate::hand::HandKind::Depot,
            Cents::new(100_000),
            jiff::civil::date(2026, 1, 1),
        ),
        testing::t0(),
    )
    .unwrap();
    crate::depot::set_value(
        ready.connection(),
        depot,
        crate::depot::Valued {
            day: jiff::civil::date(2026, 6, 30),
            worth: Cents::new(112_345),
        },
        testing::t0(),
    )
    .unwrap();
    let found = lookup(&conn, &step("kontostand"), today()).unwrap();
    let line = found
        .lines
        .iter()
        .find(|line| line.starts_with("Depot"))
        .unwrap();
    let held = crate::depot::of(&conn, depot, today()).unwrap().unwrap();
    assert_eq!(
        line,
        &format!(
            "Depot Fondsdepot: eingezahlt {}, Wert 1.123,45 € am 30.06.2026, Gewinn 123,45 € seit 01.01.2026",
            held.paid_in
        )
    );
    assert!(holds(&found, 112_345));
}

#[test]
fn the_savings_hints_are_told_with_their_figures_and_bookings() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let writing = ready.connection();
    let account = crate::statements::account_of(writing, GIRO, None, testing::t0()).unwrap();
    writing
        .execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, category_id) VALUES (?1, 0, '2026-03-31', -895, 'Entgelt', 'Beispielbank', 'Kontoführung', (SELECT id FROM categories WHERE name = 'Bankgebühren'))",
            [account],
        )
        .unwrap();
    let fee = writing.last_insert_rowid();
    let found = lookup(&conn, &step("sparhinweise"), today()).unwrap();
    assert!(
        found.lines.iter().any(|line| line.contains("8,95 €")),
        "{:?}",
        found.lines
    );
    assert!(holds(&found, 895));
    assert!(found.sources.contains(&Source::Booking(fee)));
}

/// What the model is played to ask: two lookups of a year, then the reckoning of `what` of their amounts, then the
/// answer.
fn reckoned(conn: &Connection, what: &str, answer_text: &str) -> Answer {
    let model = Scripted::new(&[
        json!({ "action": "lookups", "calls": [
            { "tool": "einnahmen_ausgaben", "year": 2026 },
            { "tool": "einnahmen_ausgaben", "year": 2025 }
        ] }),
        json!({ "action": "lookup", "tool": "rechnen", "what": what, "amounts": ["575,00 €", "100,00 €"] }),
        json!({ "action": "answer", "text": answer_text }),
        json!({ "action": "answer", "text": answer_text }),
    ]);
    answer(
        conn,
        &model,
        &asked("Um wie viel sind meine Ausgaben gestiegen?"),
    )
    .unwrap()
}

#[test]
fn a_difference_and_a_share_the_reckoning_returned_pass_the_check_of_the_amounts() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let difference = reckoned(&conn, "differenz", "Du hast 475,00 € mehr ausgegeben.");
    assert_eq!(difference.text, "Du hast 475,00 € mehr ausgegeben.");
    assert_eq!(
        difference.proofs[0].step,
        Some(2),
        "the reckoning proves it"
    );
    let share = reckoned(&conn, "anteil", "Das sind 575,0 % der Ausgaben von 2025.");
    assert_eq!(share.steps[2].found, "Anteil: 575,0 %");
}

#[test]
fn the_same_difference_written_by_the_model_without_the_reckoning_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookups", "calls": [
            { "tool": "einnahmen_ausgaben", "year": 2026 },
            { "tool": "einnahmen_ausgaben", "year": 2025 }
        ] }),
        json!({ "action": "answer", "text": "Du hast 475,00 € mehr ausgegeben." }),
        json!({ "action": "answer", "text": "Du hast 475,00 € mehr ausgegeben." }),
    ]);
    let answered = answer(
        &conn,
        &model,
        &asked("Um wie viel sind meine Ausgaben gestiegen?"),
    )
    .unwrap();
    assert_eq!(answered.text, NO_SURE_NUMBERS);
}

#[test]
fn a_reckoning_refuses_an_amount_no_lookup_returned() {
    let known: BTreeSet<String> = [written(57_500)].into();
    let found = lookup_knowing(
        &Connection::open_in_memory().unwrap(),
        &Step {
            what: Some("summe".into()),
            amounts: vec!["575,00 €".into(), "1,00 €".into()],
            ..step("rechnen")
        },
        today(),
        &known,
    )
    .unwrap();
    assert!(found.empty);
    assert!(
        found.lines[0].starts_with("Nicht gerechnet: 1,00 € steht in keinem Ergebnis"),
        "{:?}",
        found.lines
    );
    assert!(found.amounts.is_empty());
}

#[test]
fn a_comparison_with_a_year_outside_the_chat_is_refused_before_it_runs() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let model = Scripted::new(&[
        json!({ "action": "lookup", "tool": "vergleich", "year": 2026, "other_year": 2025 }),
        json!({ "action": "answer", "text": "Nichts." }),
    ]);
    let answered = answer(
        &conn,
        &model,
        &Asking {
            range: Some(2026),
            ..asked("Wie unterscheiden sich 2026 und 2025?")
        },
    )
    .unwrap();
    assert_eq!(answered.steps[0].found, "außerhalb des Bereichs 2026");
    assert!(answered.sources.is_empty());
}

/// Twelve newspapers of 2024 at a kiosk that has no party, one in each month, the one of December the dearest.
fn a_year_of_newspapers(conn: &Connection) {
    let account = crate::statements::account_of(conn, GIRO, None, testing::t0()).unwrap();
    for month in 1..=12_i64 {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, ?3, 'Buchung', 'Kiosk', 'Zeitung')",
            params![account, format!("2024-{month:02}-15"), -100 * month],
        )
        .unwrap();
    }
}

/// The ids of the bookings of the electricity category in 2026, the newest first.
fn electricity_of_2026(conn: &Connection) -> Vec<i64> {
    conn.prepare("SELECT id FROM bookings WHERE category_id IS NOT NULL AND day LIKE '2026%' ORDER BY day DESC")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn a_booking_found_is_a_row_with_its_day_party_category_account_amount_and_id() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let (id, account): (i64, String) = conn
        .query_row(
            "SELECT b.id, a.name FROM bookings b JOIN accounts a ON a.id = b.account_id WHERE b.day = '2026-02-10'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    let found = lookup(
        &conn,
        &Step {
            query: Some("Testhaus".into()),
            year: Some(2026),
            ..step("buchungen")
        },
        today(),
    )
    .unwrap();
    assert_eq!(
        found.rows[0],
        FoundRow {
            day: "10.02.2026".into(),
            label: "Testhaus Energie".into(),
            category: STROM.into(),
            account,
            amount: Cents::new(-25_000).to_string(),
            booking: Some(id),
            ..FoundRow::default()
        }
    );
}

#[test]
fn a_search_finding_more_than_the_rows_kept_counts_and_opens_every_booking() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    a_year_of_newspapers(ready.connection());
    let found = lookup(
        &conn,
        &Step {
            query: Some("Zeitung".into()),
            year: Some(2024),
            ..step("buchungen")
        },
        today(),
    )
    .unwrap();
    assert_eq!(found.rows.len(), ROWS_KEPT);
    assert_eq!((found.count, found.bookings.len()), (12, 12));
    let newest = &found.rows[0];
    assert_eq!(
        (
            newest.day.as_str(),
            newest.label.as_str(),
            newest.category.as_str()
        ),
        ("15.12.2024", "Kiosk", "")
    );
}

#[test]
fn a_category_opens_exactly_the_bookings_its_line_counts() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            query: Some("strom".into()),
            year: Some(2026),
            ..step("kategorie")
        },
        today(),
    )
    .unwrap();
    assert!(
        found.lines[0].contains("in 2 Buchungen"),
        "{:?}",
        found.lines
    );
    let electricity = electricity_of_2026(&conn);
    assert_eq!(found.count, 2);
    assert_eq!(found.bookings, electricity);
    let rows: Vec<Option<i64>> = found.rows.iter().map(|row| row.booking).collect();
    assert_eq!(rows, electricity.into_iter().map(Some).collect::<Vec<_>>());
}

#[test]
fn the_largest_bookings_keep_only_those_listed() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            what: Some("buchungen".into()),
            year: Some(2026),
            count: Some(2),
            ..step("groesste")
        },
        today(),
    )
    .unwrap();
    let amounts: Vec<&str> = found.rows.iter().map(|row| row.amount.as_str()).collect();
    assert_eq!(
        amounts,
        [
            Cents::new(-25_000).to_string(),
            Cents::new(-20_000).to_string()
        ]
    );
    assert_eq!((found.count, found.bookings.len()), (2, 2));
}

#[test]
fn the_course_of_a_year_gives_each_month_a_row_with_its_share_of_the_largest() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            ..step("verlauf")
        },
        today(),
    )
    .unwrap();
    let months: Vec<(&str, &str, Option<u8>)> = found
        .rows
        .iter()
        .map(|row| (row.label.as_str(), row.amount.as_str(), row.share))
        .collect();
    let (january, february, march) = (
        Cents::new(20_000).to_string(),
        Cents::new(25_000).to_string(),
        Cents::new(12_500).to_string(),
    );
    assert_eq!(
        months,
        [
            ("Januar 2026", january.as_str(), Some(80)),
            ("Februar 2026", february.as_str(), Some(100)),
            ("März 2026", march.as_str(), Some(50)),
        ]
    );
    assert_eq!(found.count, 3);
}

#[test]
fn a_course_keeps_every_month_of_a_year_though_they_are_more_than_the_rows_kept() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    a_year_of_newspapers(ready.connection());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2024),
            ..step("verlauf")
        },
        today(),
    )
    .unwrap();
    assert_eq!((found.rows.len(), found.count), (12, 12));
    let shares: Vec<Option<u8>> = found.rows.iter().map(|row| row.share).collect();
    // 1,00 € of 12,00 € is 8,3 %.
    assert_eq!(shares[0], Some(8));
    assert_eq!(shares[11], Some(100));
    assert_eq!(found.rows[11].label, "Dezember 2024");
}

#[test]
fn a_document_found_is_a_row_that_opens_it() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let (_, invoice) = with_documents(ready.connection());
    let found = lookup(
        &conn,
        &Step {
            query: Some("Testwerkstatt Kündigungsfrist".into()),
            ..step("dokumente")
        },
        today(),
    )
    .unwrap();
    assert_eq!(
        found.rows,
        [FoundRow {
            day: "04.05.2026".into(),
            label: "2026-05-04_Testwerkstatt_Rechnung".into(),
            amount: Cents::new(11_900).to_string(),
            document: Some(invoice),
            ..FoundRow::default()
        }]
    );
    assert_eq!(found.count, 1);
}

#[test]
fn the_payslip_of_a_month_is_a_row_with_its_netto_that_opens_it() {
    let dir = tempfile::tempdir().unwrap();
    let (ready, conn) = two_years(dir.path());
    let (payslip, _) = with_documents(ready.connection());
    let found = lookup(
        &conn,
        &Step {
            year: Some(2026),
            month: Some(12),
            ..step("gehalt")
        },
        today(),
    )
    .unwrap();
    assert_eq!(
        found.rows,
        [FoundRow {
            label: "Dezember 2026".into(),
            amount: Cents::new(260_000).to_string(),
            document: Some(payslip),
            ..FoundRow::default()
        }]
    );
}

#[test]
fn a_lookup_that_finds_nothing_keeps_no_rows() {
    let dir = tempfile::tempdir().unwrap();
    let (_ready, conn) = two_years(dir.path());
    let found = lookup(
        &conn,
        &Step {
            query: Some("Testhausen".into()),
            year: Some(2026),
            ..step("partei")
        },
        today(),
    )
    .unwrap();
    assert!(found.rows.is_empty() && found.bookings.is_empty());
    assert_eq!(found.count, 0);
}

mod readings;
