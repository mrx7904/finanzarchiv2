use super::*;
use crate::archive::{self, Opened};
use crate::evaluations::{self, Side};
use crate::hand::{self, HandKind};
use crate::testing;
use jiff::civil::date;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

const GIRO: &str = "DE89370400440532013000";
/// The account of the invented fund company a savings plan pays into.
const FUND: &str = "GB82WEST12345698765432";

/// A current account with one statement over the year 2026, which the bookings of a test hang on.
fn giro(conn: &Connection) -> (i64, i64) {
    let account =
        crate::statements::account_of(conn, GIRO, Some("Beispielbank eG"), testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 7), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2025-12-31', '2026-12-31', 500000, 500000, 0, 'x')",
        params![document, account],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    crate::accounts::refresh_opening(conn, account).unwrap();
    (account, statement)
}

/// A booking out of the current account as its statement printed it.
fn paid(
    conn: &Connection,
    (account, statement): (i64, i64),
    day: &str,
    cents: i64,
    other: Option<&str>,
    purpose: &str,
) -> i64 {
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, ?2, 0, ?3, ?4, 'Dauerauftrag', ?5, ?6)",
        params![account, statement, day, -cents, other, purpose],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn depot(conn: &Connection) -> i64 {
    hand::create_account(
        conn,
        "Fondsdepot",
        HandKind::Depot,
        Cents::new(0),
        date(2026, 1, 1),
        testing::t0(),
    )
    .unwrap()
}

fn pair_of(conn: &Connection, booking: i64) -> Option<(i64, String)> {
    conn.query_row(
        "SELECT id, rule FROM booking_pairs WHERE out_booking = ?1 AND undone_at IS NULL",
        [booking],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .unwrap()
}

fn balance(conn: &Connection, account: i64, month: i8, day: i8) -> i64 {
    crate::accounts::balance_on(conn, account, date(2026, month, day))
        .unwrap()
        .unwrap()
        .value()
}

#[test]
fn a_deposit_moved_into_a_depot_is_in_no_sum_of_spending() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = giro(conn);
    // The fund company carries a category of money out, as "Sparen und Anlegen" is one.
    let saving: i64 = conn
        .query_row(
            "SELECT id FROM categories WHERE direction = 'out' ORDER BY position LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let fund = crate::parties::party_of(conn, "Beispiel Fonds AG", None, testing::t0())
        .unwrap()
        .unwrap();
    conn.execute(
        "UPDATE parties SET category_id = ?2 WHERE id = ?1",
        params![fund, saving],
    )
    .unwrap();
    let deposit = paid(
        conn,
        giro,
        "2026-03-05",
        10_000,
        Some("Beispiel Fonds AG"),
        "Sparplan",
    );
    conn.execute(
        "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
        params![deposit, fund],
    )
    .unwrap();
    let spending = |conn: &Connection| {
        let year = evaluations::year(conn, 2026).unwrap();
        (
            year.total(Side::Spending).cents,
            year.total(Side::Spending).count,
            year.total(Side::Income).cents,
        )
    };
    assert_eq!(
        spending(conn),
        (10_000, 1, 0),
        "an ordinary booking is spending"
    );

    let depot = depot(conn);
    assert_eq!(
        crate::accounts::kinds::of(conn, depot).unwrap(),
        (
            crate::accounts::kinds::Kind::Depot,
            crate::accounts::kinds::Expects::None
        ),
        "a depot has no IBAN and expects no statement"
    );
    hand::move_to(conn, deposit, depot, testing::t0()).unwrap();
    assert_eq!(
        spending(conn),
        (0, 0, 0),
        "moved into the depot it is neither spending nor income, whatever its category"
    );
    assert_eq!(balance(conn, depot, 3, 5), 10_000);

    // A change of value is no income: nothing of it is a booking.
    set_value(
        conn,
        depot,
        date(2026, 6, 30),
        Cents::new(11_250),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(spending(conn), (0, 0, 0));
    assert_eq!(balance(conn, depot, 6, 30), 11_250);
}

#[test]
fn the_balance_of_a_depot_is_its_last_value_and_the_deposits_after_it() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = giro(conn);
    let depot = depot(conn);
    for day in ["2026-02-01", "2026-04-01", "2026-06-01"] {
        let deposit = paid(
            conn,
            giro,
            day,
            10_000,
            Some("Beispiel Fonds AG"),
            "Sparplan",
        );
        hand::move_to(conn, deposit, depot, testing::t0()).unwrap();
    }
    // Before the first value the balance is the sum of the moves.
    assert_eq!(balance(conn, depot, 1, 20), 0);
    assert_eq!(balance(conn, depot, 3, 15), 10_000);
    assert_eq!(balance(conn, depot, 12, 31), 30_000);

    // A value between two deposits: it holds from its day, and the deposits after it come on top.
    set_value(
        conn,
        depot,
        date(2026, 3, 1),
        Cents::new(10_500),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(balance(conn, depot, 2, 15), 10_000, "before the value");
    assert_eq!(balance(conn, depot, 3, 1), 10_500);
    assert_eq!(balance(conn, depot, 3, 15), 10_500);
    assert_eq!(balance(conn, depot, 4, 1), 20_500);
    assert_eq!(balance(conn, depot, 6, 1), 30_500);

    // A value on the day of a deposit holds that deposit already.
    set_value(
        conn,
        depot,
        date(2026, 4, 1),
        Cents::new(21_300),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(balance(conn, depot, 4, 1), 21_300);
    assert_eq!(balance(conn, depot, 6, 1), 31_300);

    // A value before every deposit, and one after the last.
    set_value(
        conn,
        depot,
        date(2026, 1, 15),
        Cents::new(50),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(balance(conn, depot, 1, 10), 0);
    assert_eq!(balance(conn, depot, 1, 20), 50);
    assert_eq!(balance(conn, depot, 2, 15), 10_050);
    assert_eq!(
        balance(conn, depot, 3, 15),
        10_500,
        "the later value counts"
    );
    set_value(
        conn,
        depot,
        date(2026, 7, 1),
        Cents::new(33_000),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(balance(conn, depot, 12, 31), 33_000);

    // What was paid in and what it is worth stand apart.
    let shown = of(conn, depot, date(2026, 12, 31)).unwrap().unwrap();
    assert_eq!(shown.paid_in, Cents::new(30_000));
    assert_eq!(shown.value, Some((date(2026, 7, 1), Cents::new(33_000))));

    // The days of the balances over time are the same balances, and the sum of all accounts takes them.
    let days = crate::balances::of_account(conn, depot).unwrap();
    assert_eq!(days.first().unwrap().day, date(2026, 1, 1));
    assert_eq!(days.last().unwrap().day, date(2026, 7, 1));
    for day in &days {
        assert_eq!(
            Some(day.counted),
            crate::accounts::balance_on(conn, depot, day.day).unwrap(),
            "{}",
            day.day
        );
    }
    let (_, total) = crate::balances::all(conn).unwrap();
    let giro_last = crate::accounts::balance_on(conn, giro.0, date(2026, 12, 31))
        .unwrap()
        .unwrap();
    assert_eq!(giro_last, Cents::new(470_000));
    // On a day the bank printed no balance of the current account: what it counts and what the depot is worth.
    let on_the_day = total
        .iter()
        .find(|(day, _)| *day == date(2026, 7, 1))
        .unwrap()
        .1;
    assert_eq!(on_the_day, Cents::new(470_000 + 33_000));

    // The same day again replaces the owner's own word, and a value can be taken away.
    set_value(
        conn,
        depot,
        date(2026, 7, 1),
        Cents::new(32_000),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(balance(conn, depot, 12, 31), 32_000);
    remove_value(conn, depot, date(2026, 7, 1)).unwrap();
    assert_eq!(balance(conn, depot, 12, 31), 31_300);
    assert!(matches!(
        remove_value(conn, depot, date(2026, 7, 1)),
        Err(DepotError::NotFound)
    ));
}

#[test]
fn a_value_is_whole_cents_with_its_day_and_only_the_owner_is_its_source() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let depot = depot(conn);
    set_value(
        conn,
        depot,
        date(2026, 5, 31),
        Cents::new(123_456),
        testing::t0(),
    )
    .unwrap();
    let stored: (i64, String, String) = conn
        .query_row(
            "SELECT cents, day, source FROM depot_values WHERE account_id = ?1",
            [depot],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        stored,
        (123_456, "2026-05-31".to_owned(), "owner".to_owned())
    );
    // No reader can write a value, the schema knows no other source.
    assert!(
        conn.execute(
            "INSERT INTO depot_values (account_id, day, cents, source, entered_at) VALUES (?1, '2026-06-30', 1, 'code', 'x')",
            [depot],
        )
        .is_err()
    );
    // Only a depot has a value, and none before it began.
    let cash = hand::create_account(
        conn,
        "Bargeld",
        HandKind::Cash,
        Cents::new(0),
        date(2026, 1, 1),
        testing::t0(),
    )
    .unwrap();
    assert!(matches!(
        set_value(conn, cash, date(2026, 5, 31), Cents::new(1), testing::t0()),
        Err(DepotError::NotADepot)
    ));
    assert!(matches!(
        set_value(
            conn,
            depot,
            date(2025, 12, 31),
            Cents::new(1),
            testing::t0()
        ),
        Err(DepotError::BeforeOpening(_))
    ));
    assert_eq!(of(conn, cash, date(2026, 12, 31)).unwrap(), None);
}

#[test]
fn kuenftig_immer_moves_the_next_booking_of_the_payee_and_rueckgaengig_gives_it_back() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = giro(conn);
    let depot = depot(conn);
    let plan = format!("Sparplan {FUND}");
    let earlier = paid(
        conn,
        giro,
        "2026-02-05",
        5_000,
        Some("Beispiel Fonds AG"),
        &plan,
    );
    let first = paid(
        conn,
        giro,
        "2026-03-05",
        5_000,
        Some("Beispiel Fonds AG"),
        &plan,
    );
    let pair = hand::move_to(conn, first, depot, testing::t0()).unwrap();
    can_always(conn, first).unwrap();
    always(conn, first, depot, pair, testing::t0()).unwrap();

    // The next statement brings the next rate, and a booking to someone else.
    let next = paid(
        conn,
        giro,
        "2026-04-05",
        5_000,
        Some("Beispiel Fonds AG"),
        &plan,
    );
    let shop = paid(
        conn,
        giro,
        "2026-04-06",
        2_000,
        Some("Beispiel Laden"),
        "Einkauf",
    );
    crate::moves::find(conn, testing::t0()).unwrap();

    let (moved, rule) = pair_of(conn, next).expect("the next booking of the payee is moved");
    assert_eq!(rule, RULE_ALWAYS);
    assert_eq!(pair_of(conn, shop), None, "another payee stays spending");
    assert_eq!(
        pair_of(conn, earlier),
        None,
        "a booking before the rule stays"
    );
    assert_eq!(balance(conn, depot, 12, 31), 10_000);
    let spending = |conn: &Connection| {
        evaluations::year(conn, 2026)
            .unwrap()
            .total(Side::Spending)
            .cents
    };
    assert_eq!(spending(conn), 5_000 + 2_000);
    assert_eq!(
        crate::joined::why(RULE_ALWAYS),
        crate::joined::why("move.always"),
        "the decision has its sentence for \"Warum?\""
    );
    assert_ne!(
        crate::joined::why(RULE_ALWAYS),
        crate::joined::why("unknown")
    );

    // "Rückgängig" gives the booking back, and the rule does not take it again.
    assert!(crate::moves::undo(conn, moved, testing::t0()).unwrap());
    crate::moves::find(conn, testing::t0()).unwrap();
    assert_eq!(pair_of(conn, next), None);
    assert_eq!(balance(conn, depot, 12, 31), 5_000);
    assert_eq!(spending(conn), 5_000 + 5_000 + 2_000);

    // The rule itself still stands: the rate after that is moved.
    let third = paid(
        conn,
        giro,
        "2026-05-05",
        5_000,
        Some("Beispiel Fonds AG"),
        &plan,
    );
    crate::moves::find(conn, testing::t0()).unwrap();
    assert!(pair_of(conn, third).is_some());

    // Taking back the move the rule came from ends the rule.
    assert!(crate::moves::undo(conn, pair, testing::t0()).unwrap());
    let fourth = paid(
        conn,
        giro,
        "2026-06-05",
        5_000,
        Some("Beispiel Fonds AG"),
        &plan,
    );
    crate::moves::find(conn, testing::t0()).unwrap();
    assert_eq!(pair_of(conn, fourth), None);

    // The depot goes with its values and its rules.
    set_value(
        conn,
        depot,
        date(2026, 6, 30),
        Cents::new(5_100),
        testing::t0(),
    )
    .unwrap();
    hand::remove_account(conn, depot).unwrap();
    let left: i64 = conn
        .query_row(
            "SELECT (SELECT count(*) FROM depot_values) + (SELECT count(*) FROM move_rules)",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn without_an_iban_the_rule_knows_the_payee_by_its_party() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = giro(conn);
    let depot = depot(conn);
    let first = paid(
        conn,
        giro,
        "2026-03-05",
        5_000,
        Some("Beispiel Fonds AG"),
        "Sparplan",
    );
    let next = paid(
        conn,
        giro,
        "2026-04-05",
        7_500,
        Some("Beispiel Fonds AG"),
        "Sparplan",
    );
    let shop = paid(
        conn,
        giro,
        "2026-04-06",
        2_000,
        Some("Beispiel Laden"),
        "Einkauf",
    );
    let nobody = paid(conn, giro, "2026-04-07", 100, None, "");
    crate::parties::assign(conn, testing::t0()).unwrap();

    assert!(matches!(can_always(conn, nobody), Err(DepotError::NoPayee)));
    let pair = hand::move_to(conn, first, depot, testing::t0()).unwrap();
    always(conn, first, depot, pair, testing::t0()).unwrap();
    assert_eq!(apply_rules(conn, testing::t0()).unwrap(), 1);
    assert_eq!(
        pair_of(conn, next).map(|(_, rule)| rule).as_deref(),
        Some(RULE_ALWAYS)
    );
    assert_eq!(pair_of(conn, shop), None);
    assert_eq!(balance(conn, depot, 12, 31), 12_500);
    assert_eq!(apply_rules(conn, testing::t0()).unwrap(), 0, "once each");
}
