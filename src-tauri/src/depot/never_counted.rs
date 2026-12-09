//! A depot's value and its deposits as moves are never money in or out, and its course follows its values.

use jiff::civil::date;
use rusqlite::{Connection, params};

use super::tests::{FUND, GIRO, balance, paid, ready, worth};
use super::{Changed, change_value, set_value};
use crate::evaluations::{self, Side};
use crate::hand::{self, HandKind};
use crate::money::Cents;
use crate::testing;

const PLAN: i64 = 10_000;
const SHOP: i64 = 2_500;

/// A current account whose one statement over 2026 printed the bookings of these tests: two deposits of the savings plan
/// and one purchase.
fn giro(conn: &Connection) -> (i64, i64) {
    let account =
        crate::statements::account_of(conn, GIRO, Some("Beispielbank eG"), testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 8), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let out = 2 * PLAN + SHOP;
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2025-12-31', '2026-12-31', 500000, ?3, ?4, 'x')",
        params![conn.last_insert_rowid(), account, 500_000 - out, -out],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    crate::accounts::refresh_opening(conn, account).unwrap();
    (account, statement)
}

fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .unwrap()
}

/// A booking of the statement with a party in a category.
fn booked(conn: &Connection, giro: (i64, i64), day: &str, cents: i64, party: (&str, &str)) -> i64 {
    let (name, in_category) = party;
    let booking = paid(conn, giro, day, cents, Some(FUND), name);
    let party = crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap();
    conn.execute(
        "UPDATE parties SET category_id = ?2 WHERE id = ?1",
        params![party, category(conn, in_category)],
    )
    .unwrap();
    conn.execute(
        "UPDATE bookings SET party_id = ?2, other_side = ?3 WHERE id = ?1",
        params![
            booking,
            party,
            if in_category == "Lebensmittel" {
                None
            } else {
                Some(FUND)
            }
        ],
    )
    .unwrap();
    booking
}

/// The owner's depot: made on 2026-03-05 with what it was worth that day, the savings plan of that day and of
/// 2026-05-05 out of the current account, "Sparen und Anlegen" from its party, and a purchase in a shop.
struct Owners {
    depot: i64,
    deposits: [i64; 2],
}

fn owners(conn: &Connection, first_value: i64) -> Owners {
    let giro = giro(conn);
    let saving = ("Beispiel Fonds AG", "Sparen und Anlegen");
    let deposits = [
        booked(conn, giro, "2026-03-05", PLAN, saving),
        booked(conn, giro, "2026-05-05", PLAN, saving),
    ];
    booked(
        conn,
        giro,
        "2026-03-06",
        SHOP,
        ("Beispiel Markt", "Lebensmittel"),
    );
    let depot = hand::create_account(
        conn,
        &hand::account(
            "Fondsdepot",
            HandKind::Depot,
            Cents::new(first_value),
            date(2026, 3, 5),
        ),
        testing::t0(),
    )
    .unwrap();
    Owners { depot, deposits }
}

fn move_both(conn: &Connection, owners: &Owners) {
    for deposit in owners.deposits {
        hand::move_to(conn, deposit, owners.depot, testing::t0()).unwrap();
    }
}

fn bridge(conn: &Connection) -> evaluations::steps::Bridge {
    evaluations::steps::of_year(conn, 2026, date(2026, 12, 31))
        .unwrap()
        .bridge
}

fn spent_in(bridge: &evaluations::steps::Bridge) -> Vec<(Option<String>, i64)> {
    bridge
        .spending
        .iter()
        .map(|spent| (spent.name.clone(), spent.cents))
        .collect()
}

#[test]
fn an_unmoved_deposit_shows_in_the_bridge_as_spending_and_the_value_as_a_difference_to_the_bank() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    owners(conn, PLAN);
    let before = bridge(conn);
    assert_eq!(
        spent_in(&before),
        [
            (Some("Sparen und Anlegen".to_owned()), 2 * PLAN),
            (Some("Lebensmittel".to_owned()), SHOP)
        ]
    );
    assert_eq!(before.difference, PLAN, "the depot's value has no booking");
}

#[test]
fn the_proposed_deposits_moved_leave_only_the_purchase_in_the_bridge() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let owners = owners(conn, PLAN);
    let proposed: Vec<i64> = super::deposits::proposed(conn, owners.depot)
        .unwrap()
        .into_iter()
        .map(|one| one.booking)
        .collect();
    assert_eq!(proposed, [owners.deposits[1], owners.deposits[0]]);
    move_both(conn, &owners);
    let after = bridge(conn);
    assert_eq!(spent_in(&after), [(Some("Lebensmittel".to_owned()), SHOP)]);
    assert_eq!((after.income, after.moves, after.difference), (0, 0, 0));
}

#[test]
fn a_depot_made_with_a_value_counts_a_deposit_on_that_day_and_after_it_once() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let owners = owners(conn, PLAN);
    move_both(conn, &owners);
    assert_eq!(
        balance(conn, owners.depot, 3, 5),
        PLAN,
        "the value of its day holds"
    );
    assert_eq!(balance(conn, owners.depot, 5, 5), 2 * PLAN);
    let depot = super::of(conn, owners.depot, date(2026, 12, 31))
        .unwrap()
        .unwrap();
    assert_eq!(depot.paid_in, Cents::new(2 * PLAN), "the opening is zero");
    assert_eq!(depot.value, Some(worth(date(2026, 3, 5), PLAN)));
}

#[test]
fn the_course_takes_each_value_from_its_day_before_between_and_after_the_deposits() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let owners = owners(conn, 0);
    crate::accounts::set_opening(conn, owners.depot, date(2026, 2, 1), Cents::ZERO).unwrap();
    move_both(conn, &owners);
    for (day, cents) in [
        (date(2026, 2, 10), 1_000),
        (date(2026, 4, 1), 10_500),
        (date(2026, 6, 30), 21_000),
    ] {
        set_value(conn, owners.depot, worth(day, cents), testing::t0()).unwrap();
    }
    let course = crate::balances::of_account(conn, owners.depot).unwrap();
    let on = |month: i8, day: i8| {
        crate::balances::on(&course, date(2026, month, day))
            .unwrap()
            .counted
            .value()
    };
    assert_eq!(
        [
            on(2, 9),
            on(2, 10),
            on(3, 5),
            on(4, 1),
            on(5, 5),
            on(6, 30),
            on(12, 31)
        ],
        [0, 1_000, 11_000, 10_500, 20_500, 21_000, 21_000]
    );
    let all = crate::balances::all(conn).unwrap().total;
    let giro_on =
        |day| crate::balances::total_on(&all, day).unwrap().value() - on(day.month(), day.day());
    let giro_at_end = 500_000 - 2 * PLAN - SHOP;
    assert_eq!(
        giro_on(date(2026, 12, 31)),
        giro_at_end,
        "the sum of all accounts takes the depot as its course"
    );
}

#[test]
fn a_changed_value_moves_the_course_and_counts_as_no_money() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let owners = owners(conn, PLAN);
    move_both(conn, &owners);
    set_value(
        conn,
        owners.depot,
        worth(date(2026, 6, 30), 22_000),
        testing::t0(),
    )
    .unwrap();
    change_value(
        conn,
        owners.depot,
        Changed {
            from: date(2026, 6, 30),
            to: worth(date(2026, 7, 31), 23_000),
        },
        testing::t0(),
    )
    .unwrap();
    assert_eq!(balance(conn, owners.depot, 6, 30), 2 * PLAN);
    assert_eq!(balance(conn, owners.depot, 7, 31), 23_000);
    let year = evaluations::year(conn, 2026).unwrap();
    assert_eq!(
        (
            year.total(Side::Income).cents,
            year.total(Side::Spending).cents
        ),
        (0, SHOP)
    );
}

/// The depot of requirement 7: an opening with its value, two deposits and three values in all.
fn valued(conn: &Connection) -> Owners {
    let owners = owners(conn, PLAN);
    move_both(conn, &owners);
    valued_further(conn, &owners);
    owners
}

fn valued_further(conn: &Connection, owners: &Owners) {
    for (day, cents) in [(date(2026, 4, 30), 10_400), (date(2026, 9, 30), 21_900)] {
        set_value(conn, owners.depot, worth(day, cents), testing::t0()).unwrap();
    }
}

#[test]
fn no_sum_of_the_evaluations_counts_a_value_or_a_deposit() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    valued(conn);
    let year = evaluations::year(conn, 2026).unwrap();
    assert_eq!(year.total(Side::Income).cents, 0);
    assert_eq!(year.total(Side::Spending).cents, SHOP);
    let steps = evaluations::steps::of_year(conn, 2026, date(2026, 12, 31)).unwrap();
    assert_eq!(steps.month_income.iter().sum::<i64>(), 0);
    assert_eq!(steps.months.iter().flatten().sum::<i64>(), SHOP);
    assert_eq!(
        (steps.figures.income.now, steps.figures.spending.now),
        (0, SHOP)
    );
}

#[test]
fn a_moved_booking_with_the_savings_category_of_its_party_counts_in_no_category() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    valued(conn);
    let year = evaluations::year(conn, 2026).unwrap();
    let saving = category(conn, "Sparen und Anlegen");
    assert!(
        year.categories.iter().all(|part| part.id != Some(saving)),
        "{:?}",
        year.categories
    );
}

#[test]
fn no_day_of_start_counts_a_value_or_a_deposit_as_spending() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    valued(conn);
    let start = crate::days::days(conn, date(2026, 12, 31), 400, 0).unwrap();
    let spent: i64 = start
        .booked
        .iter()
        .flat_map(|day| day.spending.iter())
        .sum();
    assert_eq!(spent, SHOP);
}

#[test]
fn no_recurring_payment_and_no_savings_hint_holds_a_deposit() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let owners = valued(conn);
    let today = date(2026, 12, 31);
    let recurring = crate::recurring::found(conn, today).unwrap();
    assert!(
        recurring.iter().all(|run| run
            .bookings
            .iter()
            .all(|booking| !owners.deposits.contains(booking))),
        "{recurring:?}"
    );
    let hints = crate::hints::found(conn, today).unwrap();
    assert!(
        hints.iter().all(|hint| hint
            .bookings
            .iter()
            .all(|booking| !owners.deposits.contains(booking))),
        "{hints:?}"
    );
}

#[test]
fn no_lookup_of_the_chat_counts_a_value_or_a_deposit_as_money_in_or_out() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    valued(conn);
    let step = crate::chat::Step {
        action: "lookup".into(),
        tool: Some("einnahmen_ausgaben".into()),
        year: Some(2026),
        ..crate::chat::Step::default()
    };
    let found = crate::chat::lookup(conn, &step, date(2026, 12, 31)).unwrap();
    let lines = found.lines.join(" ");
    assert!(lines.contains("Einnahmen 0,00 €"), "{lines}");
    assert!(
        lines.contains(&format!("Ausgaben {}", Cents::new(SHOP))),
        "{lines}"
    );
    for kept_apart in [PLAN, 2 * PLAN, 10_400, 21_900] {
        let amount = Cents::new(kept_apart).to_string();
        assert!(!lines.contains(&amount), "{lines}");
    }
}

#[test]
fn the_gain_is_the_newest_value_less_the_first_and_the_deposits_between() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let owners = owners(conn, PLAN);
    move_both(conn, &owners);
    assert_eq!(
        super::gain(conn, owners.depot).unwrap(),
        None,
        "one value has no gain"
    );
    valued_further(conn, &owners);
    assert_eq!(
        super::gain(conn, owners.depot).unwrap(),
        Some(super::Gain {
            since: date(2026, 3, 5),
            cents: Cents::new(21_900 - PLAN - PLAN),
        })
    );
}
