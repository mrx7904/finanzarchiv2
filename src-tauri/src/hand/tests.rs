use super::*;
use crate::archive::{self, Opened};
use crate::testing;
use jiff::civil::date;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

fn spent(day: &str, cents: i64, party: &str) -> Booking {
    Booking {
        day: day.to_owned(),
        cents,
        party: party.to_owned(),
        purpose: "Wochenmarkt".to_owned(),
        category: None,
    }
}

fn live(conn: &Connection, account: i64) -> Vec<(String, i64)> {
    conn.prepare("SELECT day, amount_cents FROM bookings WHERE account_id = ?1 AND replaced_by IS NULL ORDER BY day, id")
        .unwrap()
        .query_map([account], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn an_account_without_statements_never_takes_a_statement_and_one_with_them_never_a_booking_by_hand()
{
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cash = create_account(
        conn,
        &account(
            "Bargeld",
            HandKind::Cash,
            Cents::new(5_000),
            date(2026, 1, 1),
        ),
        testing::t0(),
    )
    .unwrap();
    let giro = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    assert_ne!(giro, cash);
    let without: Option<String> = conn
        .query_row("SELECT iban FROM accounts WHERE id = ?1", [cash], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(without, None);
    assert!(matches!(
        add(
            conn,
            giro,
            &spent("2026-02-01", -1_000, "Bäckerei"),
            testing::t0()
        ),
        Err(HandError::HasStatements)
    ));
    assert!(matches!(
        create_account(
            conn,
            &account("  ", HandKind::Cash, Cents::new(0), date(2026, 1, 1)),
            testing::t0(),
        ),
        Err(HandError::Name)
    ));
    let opening = crate::accounts::opening(conn, cash).unwrap().unwrap();
    assert!(opening.by_owner);
    assert_eq!(opening.balance, Cents::new(5_000));
}

#[test]
fn a_booking_by_hand_counts_and_its_change_and_removal_are_taken_back() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cash = create_account(
        conn,
        &account(
            "Bargeld",
            HandKind::Cash,
            Cents::new(5_000),
            date(2026, 1, 1),
        ),
        testing::t0(),
    )
    .unwrap();
    let id = add(
        conn,
        cash,
        &spent("2026-02-03", -1_250, "Beispiel Markt"),
        testing::t0(),
    )
    .unwrap();
    assert!(matches!(
        add(conn, cash, &spent("2026-02-03", 0, "x"), testing::t0()),
        Err(HandError::Zero)
    ));
    let (made_by, party): (String, Option<i64>) = conn
        .query_row(
            "SELECT made_by, party_id FROM bookings WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(made_by, BY_OWNER);
    assert!(party.is_some(), "the party is found or made from its name");
    assert_eq!(
        crate::accounts::balance_on(conn, cash, date(2026, 2, 28)).unwrap(),
        Some(Cents::new(3_750))
    );
    let year = crate::evaluations::year(conn, 2026).unwrap();
    assert_eq!(year.total(crate::evaluations::Side::Spending).count, 1);

    let changed = change(
        conn,
        id,
        &spent("2026-02-04", -2_000, "Beispiel Markt"),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(live(conn, cash), [("2026-02-04".to_owned(), -2_000)]);
    let removed = remove(conn, id, testing::t0()).unwrap();
    assert!(live(conn, cash).is_empty());
    assert!(
        matches!(
            undo(conn, changed, testing::t0()),
            Err(HandError::LaterChange)
        ),
        "the removal came later"
    );
    undo(conn, removed, testing::t0()).unwrap();
    assert_eq!(live(conn, cash), [("2026-02-04".to_owned(), -2_000)]);
    undo(conn, changed, testing::t0()).unwrap();
    assert_eq!(live(conn, cash), [("2026-02-03".to_owned(), -1_250)]);
    assert!(matches!(
        undo(conn, changed, testing::t0()),
        Err(HandError::AlreadyUndone)
    ));
}

#[test]
fn a_booking_of_a_statement_is_never_changed_by_hand_and_a_move_into_cash_counts_as_neither_side() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 7), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2026-03-01', '2026-03-31', 100000, 80000, -20000, 'x')",
        params![document, giro],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose) VALUES (?1, ?2, 0, '2026-03-10', -20000, 'Auszahlung', 'Geldautomat')",
        params![giro, statement],
    )
    .unwrap();
    let withdrawal = conn.last_insert_rowid();
    assert!(matches!(
        change(
            conn,
            withdrawal,
            &spent("2026-03-10", -1, "x"),
            testing::t0()
        ),
        Err(HandError::NotByHand)
    ));
    assert!(matches!(
        remove(conn, withdrawal, testing::t0()),
        Err(HandError::NotByHand)
    ));

    let cash = create_account(
        conn,
        &account("Bargeld", HandKind::Cash, Cents::new(0), date(2026, 3, 1)),
        testing::t0(),
    )
    .unwrap();
    assert!(
        matches!(
            move_to(conn, withdrawal, giro, testing::t0()),
            Err(HandError::NoMove)
        ),
        "only into an account without statements"
    );
    let pair = move_to(conn, withdrawal, cash, testing::t0()).unwrap();
    assert!(matches!(
        move_to(conn, withdrawal, cash, testing::t0()),
        Err(HandError::AlreadyMoved)
    ));
    assert_eq!(live(conn, cash), [("2026-03-10".to_owned(), 20_000)]);
    assert_eq!(
        crate::accounts::balance_on(conn, cash, date(2026, 3, 31)).unwrap(),
        Some(Cents::new(20_000))
    );
    let year = crate::evaluations::year(conn, 2026).unwrap();
    assert_eq!(
        year.total(crate::evaluations::Side::Spending).count,
        0,
        "a move is no spending"
    );
    assert_eq!(
        year.total(crate::evaluations::Side::Income).count,
        0,
        "and no income"
    );
    let amount: i64 = conn
        .query_row(
            "SELECT amount_cents FROM bookings WHERE id = ?1",
            [withdrawal],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(amount, -20_000);
    assert!(crate::moves::undo(conn, pair, testing::t0()).unwrap());
    assert!(live(conn, cash).is_empty());
}

#[test]
fn an_account_without_statements_is_removed_with_its_bookings_and_moves() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 7), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2026-03-01', '2026-03-31', 100000, 80000, -20000, 'x')",
        params![document, giro],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose) VALUES (?1, ?2, 0, '2026-03-10', -20000, 'Auszahlung', 'Geldautomat')",
        params![giro, statement],
    )
    .unwrap();
    let withdrawal = conn.last_insert_rowid();
    assert!(
        matches!(remove_account(conn, giro), Err(HandError::NotRemovable)),
        "an account with statements goes only with them"
    );

    let cash = create_account(
        conn,
        &account("Bargeld", HandKind::Cash, Cents::new(0), date(2026, 3, 1)),
        testing::t0(),
    )
    .unwrap();
    move_to(conn, withdrawal, cash, testing::t0()).unwrap();
    let bread = add(
        conn,
        cash,
        &spent("2026-03-12", -450, "Bäckerei"),
        testing::t0(),
    )
    .unwrap();
    let gone = add(
        conn,
        cash,
        &spent("2026-03-13", -100, "Kiosk"),
        testing::t0(),
    )
    .unwrap();
    change(
        conn,
        bread,
        &spent("2026-03-12", -500, "Bäckerei"),
        testing::t0(),
    )
    .unwrap();
    remove(conn, gone, testing::t0()).unwrap();
    conn.execute(
        "INSERT INTO tax_assignments (booking_id, category, made_at) VALUES (?1, 'work', 'x')",
        [bread],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO corrections (kind, booking_id, made_at) VALUES ('booking-category', ?1, 'x')",
        [bread],
    )
    .unwrap();
    assert_eq!(
        removal_of(conn, cash).unwrap(),
        Removal {
            bookings: 1,
            moves: 1
        },
        "the bread counts, the removed booking and the half of the move do not"
    );

    assert_eq!(
        remove_account(conn, cash).unwrap(),
        Removal {
            bookings: 1,
            moves: 1
        }
    );
    let left: (i64, i64, i64, i64) = conn
        .query_row(
            "SELECT (SELECT count(*) FROM accounts WHERE id = ?1), (SELECT count(*) FROM bookings WHERE account_id = ?1),
                    (SELECT count(*) FROM booking_pairs), (SELECT count(*) FROM tax_assignments)",
            [cash],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(left, (0, 0, 0, 0));
    assert!(
        !crate::moves::is_move(conn, withdrawal).unwrap(),
        "the withdrawal counts as the bank printed it"
    );
    assert_eq!(live(conn, giro), [("2026-03-10".to_owned(), -20_000)]);
    let broken: i64 = conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0);
}

#[test]
fn a_booking_by_hand_on_the_opening_day_counts_and_one_before_it_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cash = create_account(
        conn,
        &account(
            "Bargeld",
            HandKind::Cash,
            Cents::new(5_000),
            date(2026, 3, 1),
        ),
        testing::t0(),
    )
    .unwrap();
    add(
        conn,
        cash,
        &spent("2026-03-01", -1_250, "Bäckerei"),
        testing::t0(),
    )
    .unwrap();
    assert_eq!(
        crate::accounts::balance_on(conn, cash, date(2026, 3, 1)).unwrap(),
        Some(Cents::new(3_750)),
        "the owner opens the account at the start of its day"
    );
    let days = crate::balances::of_account(conn, cash).unwrap();
    assert_eq!(days.last().map(|day| day.counted), Some(Cents::new(3_750)));
    assert!(matches!(
        add(conn, cash, &spent("2026-02-28", -100, "Kiosk"), testing::t0()),
        Err(HandError::BeforeOpening(day)) if day == "01.03.2026"
    ));
}

#[test]
fn the_cash_half_of_an_owner_move_stays_a_move_when_its_statement_goes() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 7), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2026-03-01', '2026-03-31', 100000, 80000, -20000, 'x')",
        params![document, giro],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose) VALUES (?1, ?2, 0, '2026-03-10', -20000, 'Auszahlung', 'Geldautomat')",
        params![giro, statement],
    )
    .unwrap();
    let withdrawal = conn.last_insert_rowid();
    let cash = create_account(
        conn,
        &account("Bargeld", HandKind::Cash, Cents::new(0), date(2026, 3, 1)),
        testing::t0(),
    )
    .unwrap();
    move_to(conn, withdrawal, cash, testing::t0()).unwrap();
    let half: i64 = conn
        .query_row(
            "SELECT id FROM bookings WHERE account_id = ?1",
            [cash],
            |row| row.get(0),
        )
        .unwrap();
    crate::statements::forget(conn, document).unwrap();
    assert!(
        crate::moves::is_move(conn, half).unwrap(),
        "the cash that came stays a move, never income"
    );
}

#[test]
fn an_account_by_hand_keeps_its_expectation_whatever_kind_it_is_given() {
    use crate::accounts::kinds::{self, Expects, Kind};
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cash = cash_account(conn);
    let before = kinds::of(conn, cash).unwrap().expects;

    assert!(kinds::set(conn, cash, Kind::Giro, Expects::AsStatements).unwrap());

    assert_eq!(
        kinds::of(conn, cash).unwrap(),
        kinds::AccountKind {
            kind: Kind::Giro,
            expects: before
        }
    );
}

fn cash_account(conn: &Connection) -> i64 {
    create_account(
        conn,
        &account(
            "Bargeld",
            HandKind::Cash,
            Cents::new(5_000),
            date(2026, 1, 1),
        ),
        testing::t0(),
    )
    .unwrap()
}

#[test]
fn a_day_that_is_none_is_refused_as_no_day() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cash = cash_account(conn);

    let refused = add(conn, cash, &spent("2026-02-30", -500, "x"), testing::t0()).unwrap_err();
    assert_eq!(refused.to_string(), "Bitte ein Datum wählen.");
}

#[test]
fn a_change_whose_record_cannot_be_read_is_refused_as_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let cash = cash_account(conn);
    let id = add(conn, cash, &spent("2026-02-03", -500, "x"), testing::t0()).unwrap();
    let changed = change(conn, id, &spent("2026-02-03", -700, "x"), testing::t0()).unwrap();
    conn.execute(
        "UPDATE hand_changes SET before = 'kein JSON' WHERE id = ?1",
        [changed],
    )
    .unwrap();

    let refused = undo(conn, changed, testing::t0()).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Diese Änderung lässt sich nicht lesen und nicht zurücknehmen."
    );
}

#[test]
fn a_booking_of_a_statement_whose_day_is_none_is_refused_as_unreadable_when_moved() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let giro = crate::statements::account_of(
        conn,
        "DE89370400440532013000",
        Some("Beispielbank eG"),
        testing::t0(),
    )
    .unwrap();
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 7), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2026-03-01', '2026-03-31', 100000, 80000, -20000, 'x')",
        params![conn.last_insert_rowid(), giro],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, purpose) VALUES (?1, ?2, 0, 'kein Tag', -20000, 'Auszahlung', 'Geldautomat')",
        params![giro, conn.last_insert_rowid()],
    )
    .unwrap();
    let withdrawal = conn.last_insert_rowid();
    let cash = cash_account(conn);

    let refused = move_to(conn, withdrawal, cash, testing::t0()).unwrap_err();
    assert_eq!(
        refused.to_string(),
        "Der Tag dieser Buchung lässt sich nicht lesen."
    );
}
