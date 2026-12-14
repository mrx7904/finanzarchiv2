use super::*;
use crate::depot::tests::{depot, giro, paid, pair_of, ready};
use crate::evaluations::{self, Side};
use crate::hand;
use crate::money::Cents;
use crate::testing;

/// The id of a category a new archive starts with.
fn category(conn: &Connection, name: &str) -> i64 {
    conn.query_row("SELECT id FROM categories WHERE name = ?1", [name], |row| {
        row.get(0)
    })
    .unwrap()
}

/// A party with a category, as the categories by the model or the owner give it.
fn party_in(conn: &Connection, name: &str, category: i64) -> i64 {
    let party = crate::parties::party_of(conn, name, None, testing::t0())
        .unwrap()
        .unwrap();
    conn.execute(
        "UPDATE parties SET category_id = ?2 WHERE id = ?1",
        params![party, category],
    )
    .unwrap();
    party
}

fn with_party(conn: &Connection, booking: i64, party: i64) {
    conn.execute(
        "UPDATE bookings SET party_id = ?2 WHERE id = ?1",
        params![booking, party],
    )
    .unwrap();
}

fn proposed_ids(conn: &Connection, depot: i64) -> Vec<i64> {
    proposed(conn, depot)
        .unwrap()
        .into_iter()
        .map(|one| one.booking)
        .collect()
}

fn spending(conn: &Connection) -> i64 {
    evaluations::year(conn, 2026)
        .unwrap()
        .total(Side::Spending)
        .cents
}

/// A giro account, a depot from 2026-01-01, a savings plan of the fund company with "Sparen und Anlegen" from its party,
/// and a purchase in a shop.
struct Saved {
    giro: (i64, i64),
    depot: i64,
    fund: i64,
    plan: i64,
    shop: i64,
}

fn saved(conn: &Connection) -> Saved {
    let giro = giro(conn);
    let fund = party_in(
        conn,
        "Beispiel Fonds AG",
        category(conn, "Sparen und Anlegen"),
    );
    let plan = paid(
        conn,
        giro,
        "2026-03-05",
        10_000,
        Some("Beispiel Fonds AG"),
        "Sparplan",
    );
    with_party(conn, plan, fund);
    let market = party_in(conn, "Beispiel Markt", category(conn, "Lebensmittel"));
    let shop = paid(
        conn,
        giro,
        "2026-03-06",
        2_500,
        Some("Beispiel Markt"),
        "Einkauf",
    );
    with_party(conn, shop, market);
    Saved {
        giro,
        depot: depot(conn),
        fund,
        plan,
        shop,
    }
}

#[test]
fn a_booking_out_with_the_savings_category_is_proposed_and_one_of_another_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    let proposed = proposed(conn, saved.depot).unwrap();
    assert_eq!(
        proposed,
        [Proposed {
            booking: saved.plan,
            day: "2026-03-05".to_owned(),
            payee: "Beispiel Fonds".to_owned(),
            cents: -10_000,
        }]
    );
    assert!(!proposed_ids(conn, saved.depot).contains(&saved.shop));
}

#[test]
fn a_booking_that_is_half_of_a_move_is_not_proposed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    let cash = hand::create_account(
        conn,
        &hand::account(
            "Bargeld",
            hand::HandKind::Cash,
            Cents::ZERO,
            jiff::civil::date(2026, 1, 1),
        ),
        testing::t0(),
    )
    .unwrap();
    hand::move_to(conn, saved.plan, cash, testing::t0()).unwrap();
    assert_eq!(proposed_ids(conn, saved.depot), Vec::<i64>::new());
}

#[test]
fn a_booking_before_the_opening_of_the_depot_is_not_proposed() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    crate::accounts::set_opening(
        conn,
        saved.depot,
        jiff::civil::date(2026, 4, 1),
        Cents::ZERO,
    )
    .unwrap();
    assert_eq!(proposed_ids(conn, saved.depot), Vec::<i64>::new());
}

#[test]
fn ja_makes_the_move_and_takes_the_deposit_out_of_spending() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    assert_eq!(spending(conn), 12_500);
    hand::move_to(conn, saved.plan, saved.depot, testing::t0()).unwrap();
    assert_eq!(
        pair_of(conn, saved.plan).map(|(_, rule)| rule).as_deref(),
        Some(hand::MOVE_RULE)
    );
    assert_eq!(spending(conn), 2_500, "only the shop is spending");
    assert_eq!(proposed_ids(conn, saved.depot), Vec::<i64>::new());
}

#[test]
fn nein_is_kept_and_not_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    decline(conn, saved.depot, saved.plan, testing::t0()).unwrap();
    decline(conn, saved.depot, saved.plan, testing::t0()).unwrap();
    assert_eq!(proposed_ids(conn, saved.depot), Vec::<i64>::new());
    assert_eq!(pair_of(conn, saved.plan), None, "a no moves nothing");
    assert_eq!(spending(conn), 12_500);
    assert!(matches!(
        decline(conn, saved.giro.0, saved.plan, testing::t0()),
        Err(DepotError::NotADepot)
    ));
}

#[test]
fn a_nein_taken_back_is_asked_again() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    decline(conn, saved.depot, saved.plan, testing::t0()).unwrap();
    ask_again(conn, saved.depot, saved.plan).unwrap();
    ask_again(conn, saved.depot, saved.plan).unwrap();
    assert_eq!(proposed_ids(conn, saved.depot), vec![saved.plan]);
    assert!(matches!(
        ask_again(conn, saved.giro.0, saved.plan),
        Err(DepotError::NotADepot)
    ));
}

#[test]
fn rueckgaengig_gives_the_booking_back_as_spending_and_it_is_not_proposed_again() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    let pair = hand::move_to(conn, saved.plan, saved.depot, testing::t0()).unwrap();
    assert!(crate::moves::undo(conn, pair, testing::t0()).unwrap());
    assert_eq!(spending(conn), 12_500);
    assert_eq!(
        proposed_ids(conn, saved.depot),
        Vec::<i64>::new(),
        "what the owner took back is no question again"
    );
}

#[test]
fn a_payee_moved_once_is_proposed_again_without_its_category() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let saved = saved(conn);
    conn.execute(
        "UPDATE parties SET category_id = NULL WHERE id = ?1",
        [saved.fund],
    )
    .unwrap();
    let paid_by_iban = |day: &str| {
        paid(
            conn,
            saved.giro,
            day,
            5_000,
            Some(crate::depot::tests::FUND),
            "Fondssparplan",
        )
    };
    let first = paid_by_iban("2026-04-05");
    let second = paid_by_iban("2026-05-05");
    assert_eq!(proposed_ids(conn, saved.depot), Vec::<i64>::new());
    hand::move_to(conn, first, saved.depot, testing::t0()).unwrap();
    assert_eq!(proposed_ids(conn, saved.depot), [second]);
}
