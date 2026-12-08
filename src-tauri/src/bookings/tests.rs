use rusqlite::{Connection, params};

use super::*;
use crate::kinds::Kind;
use crate::money::Cents;
use crate::testing;

fn account(conn: &Connection) -> i64 {
    crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap()
}

fn party(conn: &Connection, name: &str) -> i64 {
    crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap()
}

fn booking(conn: &Connection, day: &str, cents: i64, party: Option<i64>) -> i64 {
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, party_id) VALUES (?1, 0, ?2, ?3, 'Lastschrift', 'Testhaus Energie AG', 'Abschlag', ?4)",
        params![account(conn), day, cents, party],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn document(conn: &Connection, number: u8, kind: Kind, values: &[(&str, &str)]) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at, state)
         VALUES (?1, 'pdf', ?2, ?3, 1, 'dialog', 'x', 'filed')",
        params![format!("{number:064x}"), kind.code(), format!("d{number}.pdf")],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    for (field, value) in values {
        conn.execute(
            "INSERT INTO field_values (document_id, field, printed, value, reader, read_at) VALUES (?1, ?2, ?3, ?3, 'code:5', 'x')",
            params![id, field, value],
        )
        .unwrap();
    }
    id
}

fn link(conn: &Connection, document: i64, booking: i64) -> i64 {
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, 0, 'number', '{}', 'x')",
        params![document, booking],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn pair(conn: &Connection, out: i64, into: Option<i64>) -> i64 {
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'own-iban', '{}', 'x')",
        params![out, into],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn the_totals_count_every_booking_found_and_sum_money_in_and_out_without_the_moves() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    booking(conn, "2026-03-01", 10_000, None);
    booking(conn, "2026-03-02", -2_500, None);
    let out = booking(conn, "2026-03-03", -40_000, None);
    pair(conn, out, None);
    assert_eq!(
        page::totals(conn, &Filter::default()).unwrap(),
        page::Totals {
            count: 3,
            income: 10_000,
            spending: -2_500
        }
    );
}

#[test]
fn a_typed_amount_finds_the_bookings_of_that_amount_in_or_out() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    booking(conn, "2026-03-01", 2_500, None);
    booking(conn, "2026-03-02", -2_500, None);
    booking(conn, "2026-03-03", -2_600, None);
    let typed = Filter {
        text: Some("25,00 €".into()),
        ..Filter::default()
    };
    assert_eq!(page::totals(conn, &typed).unwrap().count, 2);
}

#[test]
fn the_bookings_without_a_party_are_found_apart_from_those_of_a_party() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    booking(conn, "2026-03-01", -100, Some(energy));
    booking(conn, "2026-03-02", -200, None);
    let of = |party| Filter {
        party: Some(party),
        ..Filter::default()
    };
    assert_eq!(
        page::totals(conn, &of(PartyFilter::Of(energy)))
            .unwrap()
            .spending,
        -100
    );
    assert_eq!(
        page::totals(conn, &of(PartyFilter::Without))
            .unwrap()
            .spending,
        -200
    );
}

#[test]
fn a_booking_has_as_many_newer_before_it_as_the_list_shows_and_none_when_left_out() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let oldest = booking(conn, "2026-03-01", -100, None);
    booking(conn, "2026-03-02", -100, None);
    booking(conn, "2026-03-02", -100, None);
    assert_eq!(
        page::newer_than(conn, &Filter::default(), oldest).unwrap(),
        Some(2)
    );
    let later = Filter {
        from: Some("2026-03-02".into()),
        ..Filter::default()
    };
    assert_eq!(page::newer_than(conn, &later, oldest).unwrap(), None);
    assert_eq!(page::newer_than(conn, &later, 999).unwrap(), None);
}

#[test]
fn the_list_is_newest_first_from_its_offset_with_the_category_of_the_party_beside_its_own() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let housing = category(conn, "Miete und Wohnen");
    conn.execute(
        "UPDATE parties SET category_id = ?1 WHERE id = ?2",
        params![housing, energy],
    )
    .unwrap();
    booking(conn, "2026-03-01", -100, Some(energy));
    let newer = booking(conn, "2026-03-02", -200, Some(energy));
    booking(conn, "2026-03-03", -300, None);
    let listed = page::listed(conn, &Filter::default(), 1, 1).unwrap();
    assert_eq!(listed.len(), 1);
    let row = &listed[0];
    assert_eq!(
        (row.id, row.day.as_str(), row.cents),
        (newer, "2026-03-02", -200)
    );
    assert_eq!(
        (row.own_category, row.party_category),
        (None, Some(housing))
    );
    assert_eq!(row.account, "Beispielbank …3000");
}

#[test]
fn a_booking_lists_its_documents_in_the_order_they_were_linked_without_the_undone() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let paid = booking(conn, "2026-03-01", -8_500, None);
    let first = document(conn, 1, Kind::Invoice, &[]);
    let second = document(conn, 2, Kind::Receipt, &[]);
    let undone = document(conn, 3, Kind::Invoice, &[]);
    let one = link(conn, first, paid);
    link(conn, second, paid);
    let gone = link(conn, undone, paid);
    conn.execute("UPDATE links SET undone_at = 'x' WHERE id = ?1", [gone])
        .unwrap();
    let linked = page::linked(conn, paid).unwrap();
    assert_eq!(
        linked.iter().map(|one| one.document).collect::<Vec<_>>(),
        [first, second]
    );
    assert_eq!(
        (
            linked[0].link,
            linked[0].name.as_str(),
            linked[0].rule.as_str(),
            linked[0].file_type.as_str()
        ),
        (one, "d1.pdf", "number", "pdf")
    );
    let shown = detail::links(conn, paid).unwrap();
    assert_eq!(
        shown
            .iter()
            .map(|one| (one.id, one.document))
            .collect::<Vec<_>>(),
        [(one, first), (linked[1].link, second)]
    );
}

#[test]
fn a_move_names_the_account_of_its_other_half_and_a_half_alone_names_none() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let out = booking(conn, "2026-03-01", -5_000, None);
    let into = booking(conn, "2026-03-01", 5_000, None);
    let alone = booking(conn, "2026-03-02", -700, None);
    let both = pair(conn, out, Some(into));
    pair(conn, alone, None);
    let moved = page::moved(conn, into).unwrap().unwrap();
    assert_eq!(
        moved,
        page::Moved {
            pair: both,
            rule: "own-iban".into(),
            other_account: Some("Beispielbank …3000".into()),
            made: false
        }
    );
    assert_eq!(
        page::moved(conn, alone).unwrap().unwrap().other_account,
        None
    );
    let paired = detail::pair(conn, out).unwrap().unwrap();
    assert_eq!(
        (paired.id, paired.other, paired.made),
        (both, Some(into), false)
    );
    assert_eq!(detail::pair(conn, alone).unwrap().unwrap().other, None);
    assert_eq!(
        page::moved(conn, booking(conn, "2026-03-03", -1, None)).unwrap(),
        None
    );
}

#[test]
fn the_months_are_found_newest_first_up_to_a_month_with_their_neighbours() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let january = booking(conn, "2026-01-10", -100, None);
    booking(conn, "2026-02-10", -100, None);
    booking(conn, "2026-02-11", -100, None);
    booking(conn, "2026-04-10", -100, None);
    let all = Filter::default();
    assert_eq!(
        months::month_of(conn, january).unwrap().as_deref(),
        Some("2026-01")
    );
    assert_eq!(months::month_of(conn, 999).unwrap(), None);
    assert_eq!(
        months::newest(conn, &all, None, 2).unwrap(),
        ["2026-04", "2026-02"]
    );
    assert_eq!(
        months::newest(conn, &all, Some("2026-03".into()), 5).unwrap(),
        ["2026-02", "2026-01"]
    );
    assert_eq!(
        months::found(conn, &all).unwrap(),
        months::Found {
            bookings: 4,
            months: 3
        }
    );
    assert_eq!(
        months::next_newer(conn, &all, "2026-02")
            .unwrap()
            .as_deref(),
        Some("2026-04")
    );
    assert_eq!(
        months::next_older(conn, &all, "2026-02")
            .unwrap()
            .as_deref(),
        Some("2026-01")
    );
    assert_eq!(months::next_older(conn, &all, "2026-01").unwrap(), None);
}

#[test]
fn the_head_of_a_month_its_spending_by_category_and_its_days_leave_the_moves_out() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let housing = category(conn, "Miete und Wohnen");
    conn.execute(
        "UPDATE parties SET category_id = ?1 WHERE id = ?2",
        params![housing, energy],
    )
    .unwrap();
    booking(conn, "2026-03-01", 10_000, None);
    booking(conn, "2026-03-01", -3_000, Some(energy));
    booking(conn, "2026-03-05", -500, None);
    let out = booking(conn, "2026-03-05", -40_000, None);
    pair(conn, out, None);
    let all = Filter::default();
    assert_eq!(
        months::head(conn, &all, "2026-03").unwrap(),
        months::Head {
            count: 4,
            income: 10_000,
            spending: 3_500
        }
    );
    assert_eq!(
        months::spent_by_category(conn, &all, "2026-03").unwrap(),
        [
            months::Spent {
                category: Some(housing),
                name: Some("Miete und Wohnen".into()),
                cents: 3_000
            },
            months::Spent {
                category: None,
                name: None,
                cents: 500
            }
        ]
    );
    let days = months::days(conn, &all, "2026-03", "2026-03").unwrap();
    assert_eq!(
        days.iter()
            .map(|day| (day.day.as_str(), day.income, day.spending))
            .collect::<Vec<_>>(),
        [("2026-03-01", 10_000, 3_000), ("2026-03-05", 0, 500)]
    );
}

#[test]
fn the_head_of_a_booking_names_its_account_its_party_and_its_statement() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let paid = booking(conn, "2026-03-01", -8_500, Some(energy));
    let head = detail::head(conn, paid).unwrap();
    assert_eq!(
        (
            head.account.as_str(),
            head.day.as_str(),
            head.cents,
            head.party_id
        ),
        ("Beispielbank …3000", "2026-03-01", -8_500, Some(energy))
    );
    assert_eq!((head.statement, head.statement_name), (None, None));
    assert!(matches!(
        detail::head(conn, 999),
        Err(rusqlite::Error::QueryReturnedNoRows)
    ));
}

#[test]
fn the_documents_asking_for_a_booking_are_those_whose_open_question_names_it() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let paid = booking(conn, "2026-03-01", -8_500, None);
    let asking = document(conn, 1, Kind::Invoice, &[]);
    let answered = document(conn, 2, Kind::Invoice, &[]);
    let other = document(conn, 3, Kind::Invoice, &[]);
    for (document, candidates, answered_at) in [
        (asking, format!("[{paid}, 999]"), None),
        (answered, format!("[{paid}]"), Some("x")),
        (other, "[999]".to_owned(), None),
    ] {
        conn.execute(
            "INSERT INTO link_questions (document_id, candidates, asked_at, answered_at) VALUES (?1, ?2, 'x', ?3)",
            params![document, candidates, answered_at],
        )
        .unwrap();
    }
    assert_eq!(detail::asking_documents(conn, paid).unwrap(), [asking]);
    conn.execute(
        "UPDATE link_questions SET candidates = 'none' WHERE document_id = ?1",
        [other],
    )
    .unwrap();
    assert!(
        detail::asking_documents(conn, paid).is_err(),
        "a list that cannot be read is a failure"
    );
}

#[test]
fn the_card_of_an_invoice_shows_its_sender_number_gross_and_date() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        &[
            ("gross", "8500"),
            ("invoice_date", "2026-02-01"),
            ("invoice_number", "R-2026-7"),
            ("sender", "Testhaus Energie AG"),
        ],
    );
    let card = detail::card(conn, invoice).unwrap();
    assert_eq!(
        card,
        detail::Card {
            name: "d1.pdf".into(),
            kind: Kind::Invoice,
            file_type: "pdf".into(),
            sender: Some("Testhaus Energie AG".into()),
            number: Some("R-2026-7".into()),
            amount: Some(Cents::new(8_500)),
            day: Some("2026-02-01".into()),
        }
    );
}

#[test]
fn the_card_of_a_payslip_shows_its_employer_its_period_and_its_payout_before_its_netto() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let payslip = document(
        conn,
        1,
        Kind::Payslip,
        &[
            ("employer", "Beispiel GmbH"),
            ("period", "2026-01"),
            ("netto", "250000"),
            ("auszahlung", "240000"),
        ],
    );
    let card = detail::card(conn, payslip).unwrap();
    assert_eq!(
        (
            card.sender.as_deref(),
            card.number.as_deref(),
            card.amount,
            card.day
        ),
        (
            Some("Beispiel GmbH"),
            Some("2026-01"),
            Some(Cents::new(240_000)),
            None
        ),
        "a period is no day"
    );
}

#[test]
fn the_year_of_a_party_counts_its_bookings_of_that_year_without_the_moves() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let shown = booking(conn, "2026-03-01", -8_500, Some(energy));
    let older = booking(conn, "2026-02-01", -8_000, Some(energy));
    booking(conn, "2025-12-01", -7_000, Some(energy));
    let moved = booking(conn, "2026-04-01", -1_000, Some(energy));
    pair(conn, moved, None);
    assert_eq!(
        detail::party_year(conn, energy, 2026).unwrap(),
        detail::PartyYear {
            count: 2,
            sum: -16_500
        }
    );
    let latest = detail::latest_of_party(conn, energy, shown, 2).unwrap();
    assert_eq!(
        latest.iter().map(|brief| brief.id).collect::<Vec<_>>(),
        [moved, older],
        "the newest others, the move among them"
    );
    assert_eq!(
        detail::brief(conn, shown).unwrap(),
        Some(detail::Brief {
            id: shown,
            account: "Beispielbank …3000".into(),
            day: "2026-03-01".into(),
            cents: -8_500
        })
    );
    assert_eq!(detail::brief(conn, 999).unwrap(), None);
}

#[test]
fn needing_no_document_is_marked_for_a_booking_and_for_its_party_and_refused_without_one() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let paid = booking(conn, "2026-03-01", -8_500, Some(energy));
    let alone = booking(conn, "2026-03-02", -100, None);
    detail::set_needs_no_document(conn, paid, true).unwrap();
    assert!(detail::set_party_needs_no_document(conn, paid, true).unwrap());
    assert!(!detail::set_party_needs_no_document(conn, alone, true).unwrap());
    assert_eq!(
        detail::marked(conn, paid).unwrap(),
        detail::Marked {
            needs_no_document: true,
            party_needs_no_document: true,
            by_hand: false,
            own_category: None
        }
    );
    detail::set_needs_no_document(conn, paid, false).unwrap();
    assert!(!detail::marked(conn, paid).unwrap().needs_no_document);
}

#[test]
fn a_booking_is_named_by_its_party_or_other_side_and_its_day_and_a_gone_one_as_buchung() {
    let (_dir, ready) = testing::ready_archive();
    let conn = ready.connection();
    let energy = party(conn, "Testhaus Energie AG");
    let named = booking(conn, "2026-11-03", -100, Some(energy));
    let unnamed = booking(conn, "2026-11-04", -100, None);
    assert_eq!(
        lines::booking_line(conn, named).unwrap(),
        "Testhaus Energie · 03.11.2026"
    );
    assert_eq!(
        lines::booking_line(conn, unnamed).unwrap(),
        "Testhaus Energie AG · 04.11.2026"
    );
    assert_eq!(lines::booking_line(conn, 999).unwrap(), "Buchung");
    let document = document(conn, 1, Kind::Invoice, &[]);
    assert_eq!(lines::document_line(conn, document).unwrap(), "d1.pdf");
    assert_eq!(lines::document_line(conn, 999).unwrap(), "Dokument");
}
