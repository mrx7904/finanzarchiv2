use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn invoice(conn: &Connection, number: u8, gross: i64, date: &str) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', 'invoice', 'r.pdf', 1, 'dialog', 'x', 'filed')",
        [format!("{number:064x}")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in [
        ("gross", gross.to_string()),
        ("invoice_date", date.to_owned()),
    ] {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, page, top, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 1, 700.0, 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

fn booking(conn: &Connection, day: &str, cents: i64) -> i64 {
    let account =
        crate::statements::account_of(conn, "DE89370400440532013000", None, testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, ?2, ?3, 'Lastschrift', '')",
        params![account, day, cents],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn link(conn: &Connection, document: i64, booking: i64, cents: i64) {
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, 'test', '{}', 'x')",
        params![document, booking, cents],
    )
    .unwrap();
}

fn assignment(category: &str) -> Assignment {
    Assignment {
        category: category.to_owned(),
        share_percent: 100,
        refunded_cents: 0,
        labour_cents: None,
    }
}

#[test]
fn what_counts_is_the_amount_less_the_refund_times_the_share() {
    let mut laptop = assignment("arbeitsmittel");
    laptop.share_percent = 60;
    assert_eq!(counted(89_999, &laptop), 53_999);
    // The owner's study: the employer pays two thirds tax free, only the own third counts.
    let mut study = assignment("fortbildung");
    study.refunded_cents = 200_000;
    assert_eq!(counted(300_000, &study), 100_000);
    let mut craftsman = assignment("handwerker");
    assert_eq!(counted(50_000, &craftsman), 0);
    craftsman.labour_cents = Some(18_000);
    assert_eq!(counted(50_000, &craftsman), 18_000);
    let mut refunded = assignment("krankheit");
    refunded.refunded_cents = 9_000;
    assert_eq!(counted(5_000, &refunded), 0);
}

#[test]
fn the_tax_year_is_the_year_paid_else_the_invoice_date_with_a_note() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let paid_later = invoice(conn, 1, 120_000, "2025-12-20");
    let payment = booking(conn, "2026-01-08", -120_000);
    link(conn, paid_later, payment, 120_000);
    let unpaid = invoice(conn, 2, 4_990, "2025-11-03");
    assign(
        conn,
        On::Document(paid_later),
        &assignment("fortbildung"),
        testing::t0(),
    )
    .unwrap();
    assign(
        conn,
        On::Document(unpaid),
        &assignment("fachliteratur"),
        testing::t0(),
    )
    .unwrap();
    let this = year(conn, 2026).unwrap();
    assert_eq!(this.sections.len(), 1);
    assert_eq!(this.sections[0].category.key, "fortbildung");
    assert_eq!(
        this.sections[0].entries[0].day,
        jiff::civil::date(2026, 1, 8)
    );
    assert!(this.sections[0].entries[0].notes.is_empty());
    let before = year(conn, 2025).unwrap();
    assert_eq!(
        before.sections[0].entries[0].notes,
        vec![Note::YearFromInvoice]
    );
    assert_eq!(years(conn).unwrap(), vec![2026, 2025]);
}

#[test]
fn a_payment_is_assigned_once_on_its_document_or_its_booking() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let document = invoice(conn, 1, 8_900, "2026-02-01");
    let payment = booking(conn, "2026-02-03", -8_900);
    link(conn, document, payment, 8_900);
    assign(
        conn,
        On::Document(document),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    assert!(matches!(
        assign(
            conn,
            On::Booking(payment),
            &assignment("arbeitsmittel"),
            testing::t0()
        ),
        Err(TaxError::ThroughDocument)
    ));
    let mut half = assignment("arbeitsmittel");
    half.share_percent = 50;
    assign(conn, On::Document(document), &half, testing::t0()).unwrap();
    let this = year(conn, 2026).unwrap();
    assert_eq!(this.sections[0].entries.len(), 1);
    assert_eq!(this.sections[0].counted, 4_450);
    unassign(conn, On::Document(document), testing::t0()).unwrap();
    assign(
        conn,
        On::Booking(payment),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    assert!(matches!(
        assign(
            conn,
            On::Document(document),
            &assignment("arbeitsmittel"),
            testing::t0()
        ),
        Err(TaxError::ThroughBooking)
    ));
    assert!(matches!(
        assign(
            conn,
            On::Booking(payment),
            &assignment("nichts"),
            testing::t0()
        ),
        Err(TaxError::UnknownCategory)
    ));
}

#[test]
fn the_lump_sums_of_a_year_count_with_the_documents_against_the_pauschbetrag() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let book = invoice(conn, 1, 8_990, "2026-03-01");
    assign(
        conn,
        On::Document(book),
        &assignment("fachliteratur"),
        testing::t0(),
    )
    .unwrap();
    set_profile(
        conn,
        2026,
        &Profile {
            commute_km: 18,
            commute_days: 150,
            own_car: true,
            employer_commute_cents: 12_000,
            homeoffice_days: 60,
        },
        testing::t0(),
    )
    .unwrap();
    let this = year(conn, 2026).unwrap();
    // 18 km × 150 days × 0,38 € less 120 € support.
    assert_eq!(this.entfernungspauschale, Some(90_600));
    assert_eq!(this.homeoffice, Some(36_000));
    assert_eq!(this.werbungskosten, 135_590);
    assert_eq!(this.above_pauschbetrag, Some(12_590));
}

#[test]
fn the_entfernungspauschale_of_2025_has_two_rates_and_without_a_car_a_cap() {
    let values = year_values(2025).unwrap();
    let far = Profile {
        commute_km: 30,
        commute_days: 200,
        own_car: true,
        ..Profile::default()
    };
    assert_eq!(
        entfernungspauschale(&far, &values),
        (20 * 30 + 10 * 38) * 200
    );
    let by_train = Profile {
        commute_km: 90,
        commute_days: 220,
        own_car: false,
        ..Profile::default()
    };
    assert_eq!(entfernungspauschale(&by_train, &values), 450_000);
    let home = Profile {
        homeoffice_days: 230,
        ..Profile::default()
    };
    assert_eq!(homeoffice(&home, &values), 126_000);
}

#[test]
fn a_year_without_values_sums_without_lump_sums() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let fee = invoice(conn, 1, 50_000, "2020-04-01");
    assign(
        conn,
        On::Document(fee),
        &assignment("fortbildung"),
        testing::t0(),
    )
    .unwrap();
    let old = year(conn, 2020).unwrap();
    assert_eq!(old.values, None);
    assert_eq!(old.entfernungspauschale, None);
    assert_eq!(old.above_pauschbetrag, None);
    assert_eq!(old.werbungskosten, 50_000);
    assert_eq!(year_values(2023).unwrap().taken_from, Some(2025));
}

#[test]
fn the_reductions_of_35a_take_their_rate_and_cap_and_a_donation_above_300_needs_a_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cleaning = booking(conn, "2026-05-02", -60_000);
    assign(
        conn,
        On::Booking(cleaning),
        &assignment("haushaltsnah"),
        testing::t0(),
    )
    .unwrap();
    let painter = invoice(conn, 1, 900_000, "2026-06-10");
    let mut labour = assignment("handwerker");
    labour.labour_cents = Some(800_000);
    assign(conn, On::Document(painter), &labour, testing::t0()).unwrap();
    let roofer = invoice(conn, 2, 30_000, "2026-07-10");
    assign(
        conn,
        On::Document(roofer),
        &assignment("handwerker"),
        testing::t0(),
    )
    .unwrap();
    let small = booking(conn, "2026-12-01", -5_000);
    let large = booking(conn, "2026-12-02", -50_000);
    assign(
        conn,
        On::Booking(small),
        &assignment("spende"),
        testing::t0(),
    )
    .unwrap();
    assign(
        conn,
        On::Booking(large),
        &assignment("spende"),
        testing::t0(),
    )
    .unwrap();
    let this = year(conn, 2026).unwrap();
    assert_eq!(this.haushalt_reduction, Some(12_000));
    // 20 % of 8.000 € is 1.600 €, capped at 1.200 €.
    assert_eq!(this.handwerker_reduction, Some(120_000));
    let craftsmen = this
        .sections
        .iter()
        .find(|s| s.category.key == "handwerker")
        .unwrap();
    assert_eq!(
        craftsmen.entries[1].notes,
        vec![Note::YearFromInvoice, Note::NoLabour]
    );
    let donations = this
        .sections
        .iter()
        .find(|s| s.category.key == "spende")
        .unwrap();
    let notes: Vec<&Vec<Note>> = donations.entries.iter().map(|e| &e.notes).collect();
    assert_eq!(notes, vec![&vec![], &vec![Note::NeedsReceipt]]);
}

#[test]
fn erstausbildung_is_capped_and_every_category_names_form_and_section_without_line_numbers() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let fee = booking(conn, "2026-04-01", -700_000);
    assign(
        conn,
        On::Booking(fee),
        &assignment("erstausbildung"),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(year(conn, 2026).unwrap().erstausbildung, 600_000);
    let row = crate::commands::taxes::year_row(conn, 2026).unwrap();
    assert_eq!(
        row.groups
            .iter()
            .map(|group| group.counted.cents)
            .collect::<Vec<_>>(),
        [600_000]
    );
    for category in CATEGORIES {
        assert!(
            category.elster.contains(" · ") || category.elster.starts_with("Anlage"),
            "{}",
            category.key
        );
        assert!(!category.elster.contains("Zeile"), "{}", category.key);
    }
}

#[test]
fn the_parts_of_every_kind_of_reckoning_give_what_counts_to_the_cent() {
    use parts::Reckoning;
    let with = |category: &str, share: i64, refunded: i64, labour: Option<i64>| Assignment {
        category: category.to_owned(),
        share_percent: share,
        refunded_cents: refunded,
        labour_cents: labour,
    };
    let cases = [
        // "220,00 € × 20 % beruflich"
        (22_000, with("arbeitsmittel", 20, 0, None), "amount"),
        // A share that rounds: 899,99 € × 60 % is 539,994 €.
        (89_999, with("arbeitsmittel", 60, 0, None), "amount"),
        // "(1.440,00 € − 960,00 € erstattet) × 100 %"
        (144_000, with("fortbildung", 100, 96_000, None), "amount"),
        // Refunded above the amount: nothing, never below zero.
        (5_000, with("krankheit", 100, 9_000, None), "amount"),
        // "nur der Lohnanteil: 310,00 € von 520,00 €"
        (52_000, with("handwerker", 100, 0, Some(31_000)), "labour"),
        // A labour share above the amount counts only the amount, a refund and a share on top.
        (
            40_000,
            with("handwerker", 50, 1_000, Some(90_000)),
            "labour",
        ),
        (52_000, with("handwerker", 100, 0, None), "none"),
    ];
    for (gross, assignment, kind) in cases {
        let parts = parts::reckoning(gross, &assignment);
        let found = match parts {
            Reckoning::Amount { .. } => "amount",
            Reckoning::Labour { .. } => "labour",
            Reckoning::NoLabour { .. } => "none",
        };
        assert_eq!(found, kind, "{assignment:?}");
        assert_eq!(
            parts.counted(),
            counted(gross, &assignment),
            "{assignment:?}"
        );
    }
    assert_eq!(
        parts::reckoning(40_000, &with("handwerker", 50, 1_000, Some(90_000))),
        Reckoning::Labour {
            labour: 40_000,
            gross: 40_000,
            refunded: 1_000,
            share_percent: 50
        }
    );
}

#[test]
fn the_two_lump_sums_are_written_out_from_the_profile_and_the_values_of_the_year() {
    let profile = Profile {
        commute_km: 30,
        commute_days: 200,
        own_car: true,
        employer_commute_cents: 12_000,
        homeoffice_days: 60,
    };
    // 2025 with its two rates: 20 km × 0,30 € and 10 km × 0,38 € a day.
    let values = year_values(2025).unwrap();
    let way = parts::commute(&profile, &values);
    assert_eq!(
        (way.first_km, way.first_rate, way.rest_km, way.rest_rate),
        (20, 30, 10, 38)
    );
    assert_eq!(way.full, (20 * 30 + 10 * 38) * 200);
    assert_eq!(way.cap, None);
    assert_eq!(way.result, way.full - 12_000);
    assert_eq!(way.result, entfernungspauschale(&profile, &values));
    // 2026: 0,38 € from the first kilometre.
    let values = year_values(2026).unwrap();
    let way = parts::commute(&profile, &values);
    assert_eq!((way.first_rate, way.rest_rate), (38, 38));
    assert_eq!(way.result, entfernungspauschale(&profile, &values));
    // Without an own car the cap of 4.500,00 € lowers a long way, and the employer's support comes off the cap.
    let far = Profile {
        commute_km: 80,
        commute_days: 220,
        own_car: false,
        ..profile
    };
    let way = parts::commute(&far, &values);
    assert_eq!(way.cap, Some(450_000));
    assert!(way.full > 450_000);
    assert_eq!(way.result, 450_000 - 12_000);
    assert_eq!(way.result, entfernungspauschale(&far, &values));
    // The Homeoffice-Pauschale: the days times 6,00 €, at most 1.260,00 €.
    let home = parts::homeoffice(&profile, &values);
    assert_eq!(
        (home.days, home.per_day, home.full, home.result),
        (60, 600, 36_000, 36_000)
    );
    let all_year = Profile {
        homeoffice_days: 250,
        ..profile
    };
    let home = parts::homeoffice(&all_year, &values);
    assert_eq!(
        (home.full, home.max, home.result),
        (150_000, 126_000, 126_000)
    );
    assert_eq!(home.result, super::homeoffice(&all_year, &values));
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let found = year(ready.connection(), 2031).unwrap();
    assert!(found.values.is_none());
    assert_eq!((found.entfernungspauschale, found.homeoffice), (None, None));
}

#[test]
fn the_entries_by_day_and_the_months_hold_what_the_sections_hold() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let monitor = invoice(conn, 1, 28_900, "2025-03-10");
    let paid = booking(conn, "2025-03-14", -28_900);
    link(conn, monitor, paid, 28_900);
    assign(
        conn,
        On::Document(monitor),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    let mut chair = assignment("arbeitsmittel");
    chair.share_percent = 20;
    let stool = invoice(conn, 2, 22_000, "2025-09-19");
    assign(conn, On::Document(stool), &chair, testing::t0()).unwrap();
    let donation = booking(conn, "2025-01-15", -5_000);
    assign(
        conn,
        On::Booking(donation),
        &assignment("spende"),
        testing::t0(),
    )
    .unwrap();
    let heating = invoice(conn, 3, 52_000, "2025-11-08");
    let mut craftsman = assignment("handwerker");
    craftsman.labour_cents = Some(31_000);
    assign(conn, On::Document(heating), &craftsman, testing::t0()).unwrap();

    let found = year(conn, 2025).unwrap();
    let by_day = found.by_day();
    let in_sections: Vec<&Entry> = found
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .collect();
    assert_eq!(by_day.len(), in_sections.len());
    for entry in &in_sections {
        assert!(by_day.contains(entry));
    }
    assert!(by_day.windows(2).all(|pair| pair[0].day <= pair[1].day));
    let sections_sum: i64 = found.sections.iter().map(|section| section.counted).sum();
    assert_eq!(
        by_day.iter().map(|entry| entry.counted).sum::<i64>(),
        sections_sum
    );
    assert_eq!(by_day[0].on, On::Booking(donation));

    let months = found.months();
    assert_eq!(months.iter().map(|month| month.count).sum::<u32>(), 4);
    assert_eq!(
        months.iter().map(|month| month.gross).sum::<i64>(),
        28_900 + 22_000 + 5_000 + 52_000
    );
    assert_eq!(
        (months[2].count, months[2].gross, months[2].from_invoice),
        (1, 28_900, 0)
    );
    // Two without a payment stand by their invoice date and say so.
    assert_eq!((months[8].from_invoice, months[10].from_invoice), (1, 1));
}

#[test]
fn the_year_beside_the_next_names_each_section_with_both_sums_and_forecasts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let one = invoice(conn, 1, 28_900, "2025-03-10");
    assign(
        conn,
        On::Document(one),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    let two = invoice(conn, 2, 12_900, "2026-02-10");
    assign(
        conn,
        On::Document(two),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    let heating = invoice(conn, 3, 52_000, "2025-11-08");
    let mut craftsman = assignment("handwerker");
    craftsman.labour_cents = Some(31_000);
    assign(conn, On::Document(heating), &craftsman, testing::t0()).unwrap();
    set_profile(
        conn,
        2026,
        &Profile {
            homeoffice_days: 50,
            own_car: true,
            ..Profile::default()
        },
        testing::t0(),
    )
    .unwrap();
    use jiff::civil::date;
    let today = date(2026, 10, 28);
    let shown = parts::beside(conn, 2025, today).unwrap();
    assert_eq!(
        (shown.earlier, shown.later, shown.running),
        (2025, 2026, Some(today))
    );
    assert_eq!(parts::beside(conn, 2026, today).unwrap().earlier, 2025);
    let past = parts::beside(conn, 2023, today).unwrap();
    assert_eq!((past.earlier, past.later, past.running), (2023, 2024, None));
    let line = |wanted: parts::Line| {
        shown
            .lines
            .iter()
            .find(|line| line.line == wanted)
            .copied()
            .unwrap()
    };
    let tools = line(parts::Line::Category(category_of("arbeitsmittel").unwrap()));
    assert_eq!((tools.earlier, tools.later), (Some(28_900), Some(12_900)));
    let home = line(parts::Line::Homeoffice);
    assert_eq!((home.earlier, home.later), (Some(0), Some(30_000)));
    let group = line(parts::Line::Group(Group::Werbungskosten));
    assert_eq!((group.earlier, group.later), (Some(28_900), Some(42_900)));
    assert_eq!(group.later, Some(year(conn, 2026).unwrap().werbungskosten));
    assert_eq!(shown.alone.len(), 1);
    assert_eq!(
        (
            shown.alone[0].category.key,
            shown.alone[0].has,
            shown.alone[0].lacks,
            shown.alone[0].last
        ),
        ("handwerker", 2025, 2026, date(2025, 11, 8))
    );
}

#[test]
fn a_payment_assigned_on_both_sides_before_its_link_counts_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let bill = invoice(conn, 1, 12_000, "2026-03-01");
    let paid = booking(conn, "2026-03-05", -12_000);
    // Both assigned while they were not linked, which `assign` allows.
    assign(
        conn,
        On::Document(bill),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    assign(
        conn,
        On::Booking(paid),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    link(conn, bill, paid, -12_000);
    let counted: i64 = year(conn, 2026)
        .unwrap()
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .map(|entry| entry.counted)
        .sum();
    assert_eq!(counted, 12_000, "the payment counts once");
    assert_eq!(
        assignment_of(conn, On::Document(bill)).unwrap(),
        Some(assignment("arbeitsmittel")),
        "the assignment as it stands, for \"Zuordnung ändern …\""
    );
    let other = booking(conn, "2026-04-02", -3_000);
    assign(
        conn,
        On::Booking(other),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "UPDATE bookings SET replaced_by = id WHERE id = ?1",
        [other],
    )
    .unwrap();
    assert_eq!(
        year(conn, 2026)
            .unwrap()
            .sections
            .iter()
            .flat_map(|section| &section.entries)
            .count(),
        1
    );
}

#[test]
fn the_year_paid_of_a_document_is_not_that_of_a_booking_its_twin_replaced() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let bill = invoice(conn, 1, 12_000, "2025-12-20");
    let replaced = booking(conn, "2025-12-30", -12_000);
    let twin = booking(conn, "2026-01-02", -12_000);
    conn.execute(
        "UPDATE bookings SET replaced_by = ?2 WHERE id = ?1",
        params![replaced, twin],
    )
    .unwrap();
    link(conn, bill, replaced, -12_000);
    link(conn, bill, twin, -12_000);
    assign(
        conn,
        On::Document(bill),
        &assignment("arbeitsmittel"),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(years(conn).unwrap(), vec![2026]);
}

#[test]
fn a_booking_whose_assigned_document_counts_nowhere_counts_itself() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let bill = invoice(conn, 1, 12_000, "2026-03-01");
    conn.execute(
        "DELETE FROM field_values WHERE document_id = ?1 AND field = 'gross'",
        [bill],
    )
    .unwrap();
    let paid = booking(conn, "2026-03-05", -12_000);
    // Both assigned while they were not linked, which `assign` allows.
    for on in [On::Document(bill), On::Booking(paid)] {
        assign(conn, on, &assignment("arbeitsmittel"), testing::t0()).unwrap();
    }
    link(conn, bill, paid, -12_000);
    let counted: i64 = year(conn, 2026)
        .unwrap()
        .sections
        .iter()
        .flat_map(|section| &section.entries)
        .map(|entry| entry.counted)
        .sum();
    assert_eq!(counted, 12_000);
}

#[test]
fn a_lump_sum_of_a_year_without_values_stands_as_none_beside_one_with() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    set_profile(
        conn,
        2026,
        &Profile {
            homeoffice_days: 50,
            ..Profile::default()
        },
        testing::t0(),
    )
    .unwrap();
    let shown = parts::beside(conn, 2027, jiff::civil::date(2027, 3, 1)).unwrap();
    let home = shown
        .lines
        .iter()
        .find(|line| line.line == parts::Line::Homeoffice)
        .copied()
        .unwrap();
    assert_eq!((home.earlier, home.later), (Some(30_000), None));
    let group = shown
        .lines
        .iter()
        .find(|line| line.line == parts::Line::Group(Group::Werbungskosten))
        .copied()
        .unwrap();
    assert_eq!((group.earlier, group.later), (Some(30_000), None));
}

#[test]
fn a_way_is_reckoned_at_one_rate_within_the_first_kilometres_or_when_the_year_has_one() {
    let near = Profile {
        commute_km: 18,
        commute_days: 150,
        own_car: true,
        employer_commute_cents: 0,
        homeoffice_days: 0,
    };
    let far = Profile {
        commute_km: 30,
        ..near
    };
    let two_rates = year_values(2025).unwrap();
    let one_rate = year_values(2026).unwrap();
    assert!(parts::commute(&near, &two_rates).one_rate);
    assert!(!parts::commute(&near, &two_rates).rates_alike);
    assert!(!parts::commute(&far, &two_rates).one_rate);
    assert!(parts::commute(&far, &one_rate).one_rate);
    assert!(parts::commute(&far, &one_rate).rates_alike);
}

#[test]
fn the_homeoffice_pauschale_is_capped_only_above_the_highest_of_the_year() {
    let values = year_values(2026).unwrap();
    let days = |homeoffice_days| Profile {
        commute_km: 0,
        commute_days: 0,
        own_car: true,
        employer_commute_cents: 0,
        homeoffice_days,
    };
    assert!(!parts::homeoffice(&days(60), &values).capped);
    assert!(!parts::homeoffice(&days(210), &values).capped);
    assert!(parts::homeoffice(&days(211), &values).capped);
}
