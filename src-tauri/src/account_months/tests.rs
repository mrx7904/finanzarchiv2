use super::*;
use crate::testing::{self, ready_at as ready};

/// A statement of an account from `from` to `to` opening at `opening` with one booking of `moved`; the bank prints
/// `opening + moved + off` at its end.
#[expect(
    clippy::too_many_arguments,
    reason = "a statement of a test is its columns"
)]
fn statement(
    conn: &Connection,
    number: u32,
    account: i64,
    from: Date,
    to: Date,
    opening: i64,
    moved: i64,
    off: i64,
) -> i64 {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (?1, 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [format!("{number:064x}")],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', ?3, ?4, ?5, ?6, ?7, 'x')",
        params![document, account, from.to_string(), to.to_string(), opening, opening + moved + off, moved],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose) VALUES (?1, ?2, 0, ?3, ?4, 'Buchung', '')",
        params![account, id, to.to_string(), moved],
    )
    .unwrap();
    id
}

fn account(conn: &Connection, iban: &str) -> i64 {
    crate::statements::account_of(conn, iban, Some("Beispielbank eG"), testing::t0()).unwrap()
}

#[test]
fn each_month_takes_its_state_by_the_statements_and_the_rhythm_of_its_account() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    // Monthly from the 15th: January to April, May missing, June to October; March differs by 1,00 €.
    let giro = account(conn, "DE89370400440532013000");
    let mut balance = 100_000;
    for (number, month) in (1..).zip([1, 2, 3, 4, 6, 7, 8, 9, 10]) {
        let from = date(2026, month, 15);
        let to = date(2026, month + 1, 14);
        let off = if month == 3 { 100 } else { 0 };
        statement(conn, number, giro, from, to, balance, -2_000, off);
        balance += -2_000 + off;
    }
    let savings = account(conn, "GB82WEST12345698765432");
    statement(
        conn,
        50,
        savings,
        date(2026, 1, 1),
        date(2026, 3, 31),
        500_000,
        1_000,
        0,
    );
    statement(
        conn,
        51,
        savings,
        date(2026, 4, 1),
        date(2026, 6, 30),
        501_000,
        1_000,
        0,
    );
    let cash = account(conn, "DE00120300000000202051");
    conn.execute("UPDATE accounts SET opening_cents = 20000, opening_day = '2026-03-01', opening_source = 'owner' WHERE id = ?1", [cash]).unwrap();
    for id in [giro, savings] {
        crate::accounts::refresh_opening(conn, id).unwrap();
    }

    let shown = months(conn, date(2026, 11, 20), date(2025, 12, 1), 12).unwrap();
    let states = |id: i64| -> Vec<MonthState> {
        shown
            .iter()
            .find(|one| one.id == id)
            .unwrap()
            .months
            .iter()
            .map(|month| month.state)
            .collect()
    };
    use MonthState::*;
    // December 2025 is before the account began; a statement from the 15th covers the month whose end it holds, and
    // the gap from 15 May to 14 June leaves May missing.
    assert_eq!(
        states(giro),
        [
            None, Agrees, Agrees, Differs, Agrees, Missing, Agrees, Agrees, Agrees, Agrees, Agrees,
            None
        ]
    );
    // A quarter gives one state to its three months; a quarter after the last one is missing, the running month never.
    assert_eq!(
        states(savings),
        [
            None, Agrees, Agrees, Agrees, Agrees, Agrees, Agrees, None, None, Missing, Missing,
            None
        ]
    );
    assert_eq!(
        states(cash),
        [
            None,
            None,
            None,
            WithoutStatements,
            WithoutStatements,
            WithoutStatements,
            WithoutStatements,
            WithoutStatements,
            WithoutStatements,
            WithoutStatements,
            WithoutStatements,
            WithoutStatements
        ]
    );
    let rhythm = |id: i64| shown.iter().find(|one| one.id == id).unwrap().rhythm;
    assert_eq!(
        (rhythm(giro), rhythm(savings), rhythm(cash)),
        (Some(1), Some(3), Option::None)
    );
    let giro_months = &shown.iter().find(|one| one.id == giro).unwrap().months;
    assert_eq!(
        giro_months[1].closing,
        Some(98_000),
        "the statement of 15 January to 14 February stands in January"
    );
    assert_eq!(giro_months[5].closing, Option::None, "May has no statement");
}

#[test]
fn the_reckoning_of_a_statement_sums_and_names_its_difference() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    statement(
        conn,
        1,
        giro,
        date(2026, 3, 1),
        date(2026, 3, 31),
        100_000,
        -2_500,
        100,
    );
    let list = statements(conn, giro).unwrap();
    let one = &list[0];
    assert_eq!(one.opening + one.came + one.went, one.computed);
    assert_eq!(
        (one.computed, one.bank, one.difference),
        (97_500, 97_600, 100)
    );
}

#[test]
fn the_moves_by_pair_are_the_moves_the_evaluations_leave_out() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    let savings = account(conn, "GB82WEST12345698765432");
    let book = |account: i64, day: &str, cents: i64| -> i64 {
        conn.execute("INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose) VALUES (?1, 0, ?2, ?3, 'Buchung', '')", params![account, day, cents]).unwrap();
        conn.last_insert_rowid()
    };
    let mut pairs_made = Vec::new();
    for (day, cents) in [
        ("2026-02-01", 10_000),
        ("2026-05-01", 25_000),
        ("2026-08-01", 5_000),
    ] {
        pairs_made.push((book(giro, day, -cents), Some(book(savings, day, cents))));
    }
    pairs_made.push((book(giro, "2026-09-01", -7_000), Option::None));
    for (out, inn) in pairs_made {
        conn.execute("INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, 'move.test:1', '{}', 'x')", params![out, inn]).unwrap();
    }
    let found = pairs(conn, 2026).unwrap();
    assert_eq!(found.len(), 2);
    assert!(found[0].to.is_some());
    assert_eq!(
        (found[0].count, found[0].cents, found[0].unsure),
        (3, 40_000, 0)
    );
    assert_eq!(
        found[0].bookings.len(),
        6,
        "both halves of each of the three moves"
    );
    assert_eq!(
        found[1].bookings.len(),
        1,
        "a move without its other half has one booking"
    );
    assert_eq!(
        (
            found[1].to.as_deref(),
            found[1].count,
            found[1].cents,
            found[1].unsure
        ),
        (Option::None, 1, 7_000, 1)
    );
    // What "Auswertungen" leaves out on the side of money out: every booking out that is half of an active pair.
    let left_out: i64 = conn
        .query_row("SELECT -sum(b.amount_cents) FROM bookings b WHERE b.amount_cents < 0 AND EXISTS (SELECT 1 FROM booking_pairs m WHERE m.out_booking = b.id AND m.undone_at IS NULL)", [], |row| row.get(0))
        .unwrap();
    assert_eq!(found.iter().map(|pair| pair.cents).sum::<i64>(), left_out);
    let counted = crate::evaluations::year(conn, 2026).unwrap();
    assert_eq!(
        counted.total(crate::evaluations::Side::Spending).count,
        0,
        "no move counts as spending"
    );
}

#[test]
fn a_month_is_covered_only_by_the_days_after_the_old_balance() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    // January and March, each from the day of the old balance at the end of the month before; February is missing.
    statement(
        conn,
        1,
        giro,
        date(2025, 12, 31),
        date(2026, 1, 31),
        100_000,
        -1_000,
        0,
    );
    statement(
        conn,
        2,
        giro,
        date(2026, 2, 28),
        date(2026, 3, 31),
        90_000,
        -1_000,
        0,
    );
    let rows = months(conn, date(2026, 4, 10), date(2025, 12, 1), 4).unwrap();
    let states: Vec<(Date, MonthState)> = rows[0]
        .months
        .iter()
        .map(|month| (month.month, month.state))
        .collect();
    assert_eq!(states[1], (date(2026, 1, 1), MonthState::Agrees));
    assert_eq!(
        states[2],
        (date(2026, 2, 1), MonthState::Missing),
        "a statement from the day of an old balance covers no month before it"
    );
    assert_eq!(states[3], (date(2026, 3, 1), MonthState::Agrees));
    assert_ne!(
        states[0].1,
        MonthState::Agrees,
        "the month before the first is no statement's"
    );
}

#[test]
fn a_move_alone_that_came_in_stands_in_its_own_direction() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    let id = statement(
        conn,
        1,
        giro,
        date(2026, 2, 28),
        date(2026, 3, 31),
        0,
        30_000,
        0,
    );
    let booking: i64 = conn
        .query_row(
            "SELECT id FROM bookings WHERE statement_id = ?1",
            [id],
            |row| row.get(0),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, NULL, 'move.marked-alone:1', '{}', 'x')",
        [booking],
    )
    .unwrap();
    let found = pairs(conn, 2026).unwrap();
    assert_eq!(found[0].to.as_deref(), Some("Beispielbank …3000"));
    assert_eq!(found[0].from, UNKNOWN_SOURCE);
    assert_eq!(
        found[0].cents, 30_000,
        "a move alone that came in keeps its amount"
    );
}

fn expect(conn: &Connection, account: i64, kind: &str, expects: &str) {
    use crate::accounts::kinds::{self, Expects, Kind};
    assert!(
        kinds::set(
            conn,
            account,
            Kind::parse(kind).unwrap(),
            Expects::parse(expects).unwrap()
        )
        .unwrap()
    );
}

fn states_of(rows: &[AccountMonths], id: i64) -> Vec<MonthState> {
    rows.iter()
        .find(|one| one.id == id)
        .unwrap()
        .months
        .iter()
        .map(|month| month.state)
        .collect()
}

#[test]
fn an_account_that_expects_no_statements_has_no_missing_month() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    // Cooperative shares: one statement of January 2025, off by 1,00 €, and nothing since.
    let shares = account(conn, "DE89370400440532013000");
    statement(
        conn,
        1,
        shares,
        date(2024, 12, 31),
        date(2025, 1, 31),
        16_000,
        0,
        100,
    );
    crate::accounts::refresh_opening(conn, shares).unwrap();
    let today = date(2026, 6, 20);
    let first = date(2024, 12, 1);

    let before = months(conn, today, first, 19).unwrap();
    assert!(
        states_of(&before, shares).contains(&MonthState::Missing),
        "as a Girokonto every month after its statement is missing"
    );

    expect(conn, shares, "shares", "none");
    let rows = months(conn, today, first, 19).unwrap();
    let states = states_of(&rows, shares);
    assert!(!states.contains(&MonthState::Missing));
    assert_eq!(states[1], MonthState::Differs);
    assert!(
        states[2..].iter().all(|state| *state == MonthState::None),
        "{states:?}"
    );
    assert_eq!(rows[0].rhythm, Option::None);
}

#[test]
fn a_yearly_account_misses_a_month_only_a_year_after_the_last_one_covered() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shares = account(conn, "DE89370400440532013000");
    statement(
        conn,
        1,
        shares,
        date(2024, 12, 31),
        date(2025, 1, 31),
        16_000,
        0,
        0,
    );
    crate::accounts::refresh_opening(conn, shares).unwrap();
    expect(conn, shares, "shares", "yearly");
    // From January 2025 on: the covered month, the eleven after it, then January and February 2026.
    let rows = months(conn, date(2026, 6, 20), date(2025, 1, 1), 14).unwrap();
    let states = states_of(&rows, shares);
    assert_eq!(states[0], MonthState::Agrees);
    assert!(
        states[1..=11]
            .iter()
            .all(|state| *state == MonthState::None),
        "the eleven months after its statement are not missing: {states:?}"
    );
    assert_eq!(states[12], MonthState::Missing, "a whole year has passed");
    assert_eq!(states[13], MonthState::Missing, "the thirteenth month");
    assert_eq!(rows[0].rhythm, Some(12));

    statement(
        conn,
        2,
        shares,
        date(2025, 12, 31),
        date(2026, 1, 31),
        16_000,
        0,
        0,
    );
    let rows = months(conn, date(2026, 6, 20), date(2025, 1, 1), 14).unwrap();
    let states = states_of(&rows, shares);
    assert!(!states.contains(&MonthState::Missing), "{states:?}");
    assert_eq!(states[12], MonthState::Agrees);
}

#[test]
fn a_girokonto_still_shows_a_gap_of_one_month_and_a_fixed_rhythm_is_used() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = account(conn, "DE89370400440532013000");
    for (number, month) in [(1, 1), (2, 3)] {
        statement(
            conn,
            number,
            giro,
            date(2026, month, 1).yesterday().unwrap(),
            date(2026, month, 1).last_of_month(),
            100_000,
            -1_000,
            0,
        );
    }
    crate::accounts::refresh_opening(conn, giro).unwrap();
    let shown = |conn: &Connection| {
        let rows = months(conn, date(2026, 8, 10), date(2026, 1, 1), 8).unwrap();
        (states_of(&rows, giro), rows[0].rhythm)
    };
    use MonthState::*;
    let (states, rhythm) = shown(conn);
    assert_eq!(
        states,
        [
            Agrees, Missing, Agrees, Missing, Missing, Missing, Missing, None
        ]
    );
    assert_eq!(rhythm, Some(1));

    // Quarterly by the owner's word, though its statements cover a month each: the gap between two statements stays,
    // after the last one a month is missing once a quarter has passed.
    expect(conn, giro, "giro", "quarterly");
    let (states, rhythm) = shown(conn);
    assert_eq!(
        states,
        [Agrees, Missing, Agrees, None, None, Missing, Missing, None]
    );
    assert_eq!(rhythm, Some(3));
}

#[test]
fn a_month_lacks_when_its_statement_is_missing_or_differs_from_the_bank() {
    use MonthState::*;
    assert!(Missing.lacks());
    assert!(Differs.lacks());
    assert!(!Agrees.lacks());
    assert!(!WithoutStatements.lacks());
    assert!(!None.lacks());
}

#[test]
fn a_month_crosses_the_border_as_the_word_it_was_sent_as_before() {
    let words = [
        (MonthState::Agrees, "agrees"),
        (MonthState::Differs, "differs"),
        (MonthState::Missing, "missing"),
        (MonthState::WithoutStatements, "without"),
        (MonthState::None, "none"),
    ];
    for (state, word) in words {
        assert_eq!(serde_json::to_value(state).unwrap(), word);
    }
}
