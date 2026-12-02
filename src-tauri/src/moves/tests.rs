use super::*;
use crate::archive::{self, Opened};
use crate::testing;

fn ready(dir: &std::path::Path) -> archive::Archive {
    match archive::open(&dir.join(archive::FILE_NAME), testing::t0()).unwrap() {
        Opened::Ready(ready) => ready,
        other => panic!("{other:?}"),
    }
}

const GIRO: &str = "DE89370400440532013000";
const SAVINGS: &str = "GB82WEST12345698765432";

fn booking(
    conn: &Connection,
    account: i64,
    day: &str,
    cents: i64,
    kind: &str,
    other: &str,
    purpose: &str,
) -> i64 {
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6)",
        params![account, day, cents, kind, other, purpose],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn accounts(conn: &Connection) -> (i64, i64) {
    (
        crate::statements::account_of(conn, GIRO, Some("Beispielbank eG"), testing::t0()).unwrap(),
        crate::statements::account_of(conn, SAVINGS, Some("Beispielbank eG"), testing::t0())
            .unwrap(),
    )
}

fn pairs(conn: &Connection) -> Vec<(i64, Option<i64>, String)> {
    conn.prepare("SELECT out_booking, in_booking, rule FROM booking_pairs WHERE undone_at IS NULL ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
}

#[test]
fn a_booking_naming_an_own_iban_is_paired_with_the_other_half() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    let out = booking(
        conn,
        giro,
        "2026-01-10",
        -50_000,
        "Überweisung",
        "Erika Musterfrau",
        "Sparen IBAN: GB82 WEST 1234 5698 7654 32",
    );
    let into = booking(
        conn,
        savings,
        "2026-01-10",
        50_000,
        "Gutschrift",
        "Erika Musterfrau",
        "Sparen",
    );
    booking(
        conn,
        giro,
        "2026-01-10",
        -50_000,
        "Lastschrift",
        "Muster Vermietung",
        "Miete",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), 1);
    assert_eq!(pairs(conn), [(out, Some(into), RULE_OWN_IBAN.to_owned())]);
    assert_eq!(find(conn, testing::t0()).unwrap(), 0, "never twice");
    assert!(is_move(conn, out).unwrap() && is_move(conn, into).unwrap());
}

#[test]
fn without_a_statement_on_the_other_side_the_app_makes_the_other_half() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    let out = booking(
        conn,
        giro,
        "2026-01-10",
        -50_000,
        "Überweisung",
        "Erika Musterfrau",
        "IBAN: GB82WEST12345698765432",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), 1);
    let found = pairs(conn);
    let [(found_out, Some(made), _)] = found.as_slice() else {
        panic!("one pair with a half: {found:?}")
    };
    let (found_out, made) = (*found_out, *made);
    assert_eq!(found_out, out);
    let (account, cents, by): (i64, i64, Option<String>) = conn
        .query_row(
            "SELECT account_id, amount_cents, made_by FROM bookings WHERE id = ?1",
            [made],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (account, cents, by.as_deref()),
        (savings, 50_000, Some(RULE_OWN_IBAN))
    );
    let pair: i64 = conn
        .query_row("SELECT id FROM booking_pairs", [], |row| row.get(0))
        .unwrap();
    assert!(undo(conn, pair, testing::t0()).unwrap());
    assert!(!is_move(conn, out).unwrap());
    let counts: i64 = conn
        .query_row(
            "SELECT count(*) FROM bookings WHERE id = ?1 AND replaced_by IS NULL",
            [made],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(counts, 0, "the made half counts no more");
    assert_eq!(
        find(conn, testing::t0()).unwrap(),
        0,
        "an undone pair is not made again"
    );
}

#[test]
fn a_marked_move_and_a_same_day_pair_of_one_bank_are_moves() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    let marked = booking(
        conn,
        giro,
        "2026-02-01",
        -10_000,
        "Umbuchung",
        "Erika Musterfrau",
        "Tagesgeld",
    );
    let marked_in = booking(
        conn,
        savings,
        "2026-02-01",
        10_000,
        "Gutschrift",
        "Erika Musterfrau",
        "",
    );
    let out = booking(
        conn,
        savings,
        "2026-02-03",
        -7_500,
        "Überweisung",
        "Erika Musterfrau",
        "",
    );
    let into = booking(
        conn,
        giro,
        "2026-02-03",
        7_500,
        "Gutschrift",
        "Erika Musterfrau",
        "",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), 2);
    let found = pairs(conn);
    assert!(
        found.contains(&(marked, Some(marked_in), RULE_MARKED.to_owned())),
        "{found:?}"
    );
    assert!(
        found.contains(&(out, Some(into), RULE_SAME_DAY.to_owned())),
        "{found:?}"
    );
}

#[test]
fn the_bank_itself_is_never_an_own_account() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    // A dividend of the share of the bank names an own IBAN in its purpose (lesson of 1.0).
    booking(
        conn,
        giro,
        "2026-03-01",
        1_200,
        "Dividende",
        "Beispielbank eG",
        "Dividende Anteil IBAN: GB82WEST12345698765432",
    );
    booking(
        conn,
        savings,
        "2026-03-01",
        -1_200,
        "Überweisung",
        "Beispielbank eG",
        "",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), 0);
    // Two equal bookings the same day leave the pair unclear: none is made.
    booking(
        conn,
        giro,
        "2026-03-05",
        -900,
        "Überweisung",
        "Erika Musterfrau",
        "",
    );
    booking(
        conn,
        savings,
        "2026-03-05",
        900,
        "Gutschrift",
        "Erika Musterfrau",
        "",
    );
    booking(
        conn,
        savings,
        "2026-03-05",
        900,
        "Gutschrift",
        "Erika Musterfrau",
        "",
    );
    assert_eq!(find(conn, testing::t0()).unwrap(), 0);
}

#[test]
fn a_made_half_gives_way_when_the_statement_of_its_account_arrives() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    let out = booking(
        conn,
        giro,
        "2026-01-10",
        -50_000,
        "Überweisung",
        "Erika Musterfrau",
        "IBAN: GB82WEST12345698765432",
    );
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM bookings WHERE made_by IS NOT NULL",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
    // The savings statement arrives later with its own booking of the move.
    let into = booking(
        conn,
        savings,
        "2026-01-10",
        50_000,
        "Gutschrift",
        "Erika Musterfrau",
        "",
    );
    assert_eq!(
        give_way(conn, savings, "2025-12-31", "2026-01-31").unwrap(),
        1
    );
    find(conn, testing::t0()).unwrap();
    assert_eq!(pairs(conn), [(out, Some(into), RULE_OWN_IBAN.to_owned())]);
    assert_eq!(
        conn.query_row(
            "SELECT count(*) FROM bookings WHERE made_by IS NOT NULL",
            [],
            |row| row.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn saved_change_equal_moves_of_a_day_and_a_move_without_its_other_half_are_moves() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    // A bank whose short name stands inside a word of the other side (#108).
    let giro = crate::statements::account_of(conn, GIRO, Some("ING"), testing::t0()).unwrap();
    let savings = crate::statements::account_of(conn, SAVINGS, Some("ING"), testing::t0()).unwrap();
    let out = booking(
        conn,
        giro,
        "2026-11-27",
        -33,
        "Überweisung",
        "Kleingeld Beispiel - Sparen",
        "Aus Kauf 9,67- bei BEISPIEL",
    );
    let into = booking(
        conn,
        savings,
        "2026-11-27",
        33,
        "Gutschrift",
        "Kleingeld Beispiel - Sparen",
        "Aus Kauf 9,67- bei BEISPIEL",
    );
    // Three equal moves on one day, one money split into parts.
    let outs: Vec<i64> = (0..3)
        .map(|_| {
            booking(
                conn,
                giro,
                "2025-10-06",
                -10_000,
                "Umbuchung",
                "Erika Musterfrau",
                "Teil",
            )
        })
        .collect();
    let ins: Vec<i64> = (0..3)
        .map(|_| {
            booking(
                conn,
                savings,
                "2025-10-06",
                10_000,
                "Umbuchung",
                "Erika Musterfrau",
                "Teil",
            )
        })
        .collect();
    // A move the bank marks as internal, whose other account has no statement in the archive.
    let alone = booking(
        conn,
        giro,
        "2023-03-03",
        -25_000,
        "Umbuchung",
        "Erika Musterfrau",
        "Rück TAN: Auftrag nicht TAN-pflichtig, da interne Umbuchung",
    );
    // A payment to someone else is no move.
    let paid = booking(
        conn,
        giro,
        "2023-03-03",
        -2_000,
        "Überweisung",
        "Beispiel Laden",
        "Rechnung 7",
    );

    find(conn, testing::t0()).unwrap();
    let found = pairs(conn);
    assert!(
        found.contains(&(out, Some(into), RULE_SAME_DAY.to_owned())),
        "{found:?}"
    );
    for (o, i) in outs.iter().zip(&ins) {
        assert!(
            found.contains(&(*o, Some(*i), RULE_MARKED.to_owned())),
            "in the order booked: {found:?}"
        );
    }
    assert!(found.contains(&(alone, None, RULE_MARKED_ALONE.to_owned())));
    assert!(found.iter().all(|(o, i, _)| *o != paid && *i != Some(paid)));
    assert_eq!(found.len(), 5);

    // The other half read later takes the place of the half alone.
    let other = booking(
        conn,
        savings,
        "2023-03-03",
        25_000,
        "Umbuchung",
        "Erika Musterfrau",
        "Rück",
    );
    find(conn, testing::t0()).unwrap();
    let found = pairs(conn);
    assert!(
        found.contains(&(alone, Some(other), RULE_MARKED.to_owned())),
        "{found:?}"
    );
    assert_eq!(found.len(), 5, "searched again, never doubled");
}

/// A statement document of the giro account with one booking naming the savings IBAN (#125).
fn statement_with_move(conn: &Connection, giro: i64) -> (i64, i64) {
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 5), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2025-12-31', '2026-01-31', 100000, 50000, -50000, 'x')",
        params![document, giro],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, ?2, 0, '2026-01-10', -50000, 'Überweisung', 'Erika Musterfrau', 'IBAN: GB82WEST12345698765432')",
        params![giro, statement],
    )
    .unwrap();
    (document, conn.last_insert_rowid())
}

fn made_halves(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT count(*) FROM bookings WHERE made_by IS NOT NULL",
        [],
        |row| row.get(0),
    )
    .unwrap()
}

#[test]
fn a_made_half_goes_with_the_statement_of_its_other_half() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, _) = accounts(conn);
    let (document, _) = statement_with_move(conn, giro);
    find(conn, testing::t0()).unwrap();
    assert_eq!(made_halves(conn), 1);
    crate::statements::forget(conn, document).unwrap();
    assert_eq!(
        made_halves(conn),
        0,
        "no half outlives its pair, so none counts as income"
    );
    let broken: i64 = conn
        .query_row("SELECT count(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(broken, 0);
}

#[test]
fn an_undone_move_stays_undone_and_a_category_on_the_half_blocks_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    let (_, out) = statement_with_move(conn, giro);
    find(conn, testing::t0()).unwrap();
    let (pair, half): (i64, i64) = conn
        .query_row("SELECT id, in_booking FROM booking_pairs", [], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })
        .unwrap();
    // The owner gave the half a category and took the move back.
    conn.execute(
        "INSERT INTO corrections (kind, booking_id, made_at) VALUES ('booking-category', ?1, 'x')",
        [half],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO tax_assignments (booking_id, category, made_at) VALUES (?1, 'work', 'x')",
        [half],
    )
    .unwrap();
    assert!(undo(conn, pair, testing::t0()).unwrap());
    // The savings statement arrives with its own booking of that day.
    let into = booking(
        conn,
        savings,
        "2026-01-10",
        50_000,
        "Gutschrift",
        "Erika Musterfrau",
        "",
    );
    assert_eq!(
        give_way(conn, savings, "2025-12-31", "2026-01-31").unwrap(),
        1,
        "the half goes though a correction and a tax assignment pointed at it"
    );
    assert_eq!(made_halves(conn), 0);
    find(conn, testing::t0()).unwrap();
    assert!(
        !is_move(conn, out).unwrap() && !is_move(conn, into).unwrap(),
        "the move the owner took back is not found again"
    );
}

// ---------- #171: moves found whole ----------

/// An invented owner, as the bank prints the name on both halves of a move.
const OWNER: &str = "Erika Beispiel";
/// A third own account. Its IBAN has no valid check sum, so no text can name it.
const THIRD: &str = "DE00123456780000004711";

/// The owner's full name is known from a pair by an own IBAN whose two halves both print it.
fn known_owner(conn: &Connection, giro: i64, savings: i64) {
    booking(
        conn,
        giro,
        "2025-01-07",
        -1_100,
        "Überweisung",
        OWNER,
        "Sparen IBAN: GB82WEST12345698765432",
    );
    booking(
        conn,
        savings,
        "2025-01-07",
        1_100,
        "Gutschrift",
        OWNER,
        "Sparen",
    );
}

/// A pair as stored: id, out, in, rule, decided, undone.
type PairRow = (i64, i64, Option<i64>, String, String, Option<String>);

fn pair_of(conn: &Connection, booking: i64) -> Option<(Option<i64>, String)> {
    conn.query_row(
        "SELECT CASE WHEN out_booking = ?1 THEN in_booking ELSE out_booking END, rule FROM booking_pairs
         WHERE (out_booking = ?1 OR in_booking = ?1) AND undone_at IS NULL",
        [booking],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .optional()
    .unwrap()
}

fn income_and_spending(conn: &Connection, year: i32) -> (i64, i64) {
    let year = crate::evaluations::year(conn, year).unwrap();
    (
        year.total(crate::evaluations::Side::Income).cents,
        year.total(crate::evaluations::Side::Spending).cents,
    )
}

#[test]
fn a_chain_of_three_accounts_is_paired_half_by_half_when_the_middle_statement_comes_last() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    let third =
        crate::statements::account_of(conn, THIRD, Some("Beispielbank eG"), testing::t0()).unwrap();
    // The money leaves the first account and reaches the third on the same day.
    let first_out = booking(
        conn,
        giro,
        "2026-06-02",
        -80_000,
        "Überweisung",
        OWNER,
        "Übertrag",
    );
    let third_in = booking(
        conn,
        third,
        "2026-06-02",
        80_000,
        "Gutschrift",
        OWNER,
        "Übertrag",
    );
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        pairs(conn),
        [(first_out, Some(third_in), RULE_SAME_DAY.to_owned())],
        "by amount alone, as long as the account between them is not read"
    );
    // The statement of the account in the middle is read last: the money ran through it.
    let middle_in = booking(
        conn,
        savings,
        "2026-06-02",
        80_000,
        "Gutschrift",
        OWNER,
        "Übertrag IBAN: DE89 3704 0044 0532 0130 00",
    );
    let middle_out = booking(
        conn,
        savings,
        "2026-06-02",
        -80_000,
        "Überweisung",
        OWNER,
        "Übertrag",
    );
    find(conn, testing::t0()).unwrap();
    let found = pairs(conn);
    assert!(
        found.contains(&(first_out, Some(middle_in), RULE_OWN_IBAN.to_owned())),
        "the half that names the first account is its other half: {found:?}"
    );
    assert!(
        found.contains(&(middle_out, Some(third_in), RULE_OWN_NAME.to_owned())),
        "the owner's name is known from the first pair now: {found:?}"
    );
    assert_eq!(
        found.len(),
        2,
        "no half of the chain stays alone: {found:?}"
    );
    assert_eq!(made_halves(conn), 0);
    assert_eq!(income_and_spending(conn, 2026), (0, 0));
}

#[test]
fn the_halves_of_a_pair_by_an_own_iban_may_lie_three_bank_days_apart_or_share_the_value_day() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    // Out on a Friday, in on the Tuesday after: two bank days.
    let out = booking(
        conn,
        giro,
        "2026-06-05",
        -30_000,
        "Überweisung",
        OWNER,
        "Sparen IBAN: GB82WEST12345698765432",
    );
    let into = booking(
        conn,
        savings,
        "2026-06-09",
        30_000,
        "Gutschrift",
        OWNER,
        "Sparen",
    );
    // Seven bank days apart is another money.
    let far_out = booking(
        conn,
        giro,
        "2026-07-01",
        -40_000,
        "Überweisung",
        OWNER,
        "Sparen IBAN: GB82WEST12345698765432",
    );
    let far_in = booking(
        conn,
        savings,
        "2026-07-10",
        40_000,
        "Gutschrift",
        "Beispiel Arbeitgeber GmbH",
        "Prämie",
    );
    // Seven bank days apart, and the bank gives both the same value day.
    let valued_out = booking(
        conn,
        giro,
        "2026-08-03",
        -50_000,
        "Überweisung",
        OWNER,
        "Sparen IBAN: GB82WEST12345698765432",
    );
    let valued_in = booking(
        conn,
        savings,
        "2026-08-12",
        50_000,
        "Gutschrift",
        OWNER,
        "Sparen",
    );
    conn.execute(
        "UPDATE bookings SET value_day = '2026-08-03' WHERE id IN (?1, ?2)",
        params![valued_out, valued_in],
    )
    .unwrap();
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        pair_of(conn, out),
        Some((Some(into), RULE_OWN_IBAN.to_owned()))
    );
    assert_eq!(
        pair_of(conn, valued_out),
        Some((Some(valued_in), RULE_OWN_IBAN.to_owned()))
    );
    assert_eq!(pair_of(conn, far_in), None, "too far apart");
    assert_ne!(
        pair_of(conn, far_out).and_then(|(other, _)| other),
        Some(far_in)
    );
}

#[test]
fn bank_days_leave_the_weekend_out() {
    assert_eq!(bank_days_apart("2026-06-05", "2026-06-05"), Some(0));
    assert_eq!(bank_days_apart("2026-06-05", "2026-06-08"), Some(1));
    assert_eq!(bank_days_apart("2026-06-09", "2026-06-05"), Some(2));
    assert_eq!(bank_days_apart("2026-06-04", "2026-06-09"), Some(3));
    assert!(
        bank_days_apart("2026-06-04", "2026-06-10").is_some_and(|apart| apart > BANK_DAYS_APART)
    );
    assert_eq!(bank_days_apart("2026-06-04", "no day"), None);
}

#[test]
fn of_two_bookings_of_one_amount_the_one_with_the_owners_name_is_the_other_half() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    known_owner(conn, giro, savings);
    // Both halves print the owner's name, and a stranger pays the same amount the same day.
    let out = booking(
        conn,
        giro,
        "2026-06-02",
        -25_000,
        "Überweisung",
        OWNER,
        "Übertrag",
    );
    let into = booking(
        conn,
        savings,
        "2026-06-02",
        25_000,
        "Gutschrift",
        OWNER,
        "Übertrag",
    );
    let stranger = booking(
        conn,
        savings,
        "2026-06-02",
        25_000,
        "Gutschrift",
        "Fremde Firma GmbH",
        "Erstattung",
    );
    // Only the half that came in prints the name, the bank marks the other as a move.
    let marked_out = booking(
        conn,
        giro,
        "2026-06-03",
        -26_000,
        "Umbuchung",
        "Tagesgeld",
        "",
    );
    let marked_in = booking(conn, savings, "2026-06-03", 26_000, "Gutschrift", OWNER, "");
    let other_stranger = booking(
        conn,
        savings,
        "2026-06-03",
        26_000,
        "Gutschrift",
        "Fremde Firma GmbH",
        "Erstattung",
    );
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        pair_of(conn, out),
        Some((Some(into), RULE_OWN_NAME.to_owned()))
    );
    assert_eq!(
        pair_of(conn, marked_out),
        Some((Some(marked_in), RULE_MARKED.to_owned()))
    );
    assert_eq!(pair_of(conn, stranger), None);
    assert_eq!(pair_of(conn, other_stranger), None);
    assert_eq!(
        income_and_spending(conn, 2026),
        (25_000 + 26_000, 0),
        "only the stranger's money is income"
    );
}

#[test]
fn money_from_the_owners_full_name_is_a_move_and_a_relatives_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    known_owner(conn, giro, savings);
    // The owner is known from the pairs by an own IBAN, so the first search makes them.
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        owner_names(conn).unwrap(),
        [vec!["beispiel".to_owned(), "erika".to_owned()]]
    );
    // From an own account that is not in the archive, also without an IBAN.
    let from_owner = booking(
        conn,
        giro,
        "2026-06-10",
        120_000,
        "Gutschrift",
        OWNER,
        "Übertrag",
    );
    let turned = booking(
        conn,
        giro,
        "2026-06-11",
        5_000,
        "Gutschrift",
        "BEISPIEL, ERIKA",
        "Übertrag",
    );
    let to_owner = booking(
        conn,
        giro,
        "2026-06-12",
        -9_000,
        "Überweisung",
        OWNER,
        "Sparplan",
    );
    // A relative of the same family name is never the owner, alone or beside the owner.
    let relative = booking(
        conn,
        giro,
        "2026-06-13",
        70_000,
        "Gutschrift",
        "Max Beispiel",
        "Geschenk",
    );
    let both = booking(
        conn,
        giro,
        "2026-06-14",
        -3_000,
        "Überweisung",
        "Erika Beispiel und Max Beispiel",
        "Haushalt",
    );
    find(conn, testing::t0()).unwrap();
    for alone in [from_owner, turned, to_owner] {
        assert_eq!(
            pair_of(conn, alone),
            Some((None, RULE_OWN_NAME_ALONE.to_owned())),
            "a move whose other account the archive does not know"
        );
    }
    assert_eq!(pair_of(conn, relative), None);
    assert_eq!(pair_of(conn, both), None);
    assert_eq!(income_and_spending(conn, 2026), (70_000, 3_000));
    assert_eq!(
        made_halves(conn),
        0,
        "no booking is made, so the balance of the account stays the bank's"
    );
    assert_ne!(
        crate::joined::why(RULE_OWN_NAME_ALONE),
        crate::joined::why("unknown")
    );
    assert_ne!(
        crate::joined::why(RULE_OWN_NAME),
        crate::joined::why(RULE_OWN_NAME_ALONE)
    );

    // "Keine Umbuchung" is the owner's word: the rule does not take the booking again.
    let pair: i64 = conn
        .query_row(
            "SELECT id FROM booking_pairs WHERE out_booking = ?1",
            [from_owner],
            |row| row.get(0),
        )
        .unwrap();
    assert!(undo(conn, pair, testing::t0()).unwrap());
    // And a category the owner gave a booking says what it is.
    conn.execute(
        "UPDATE bookings SET category_id = (SELECT id FROM categories ORDER BY id LIMIT 1) WHERE id = ?1",
        [turned],
    )
    .unwrap();
    find(conn, testing::t0()).unwrap();
    assert_eq!(pair_of(conn, from_owner), None);
    assert_eq!(pair_of(conn, turned), None);
    assert_eq!(
        pair_of(conn, to_owner),
        Some((None, RULE_OWN_NAME_ALONE.to_owned()))
    );
}

#[test]
fn a_payout_of_the_paypal_balance_is_a_move_from_the_wallet_and_a_refund_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, _) = accounts(conn);
    let paypal = "PayPal Europe S.a.r.l. et Cie S.C.A";
    let instant = booking(
        conn,
        giro,
        "2026-06-01",
        15_000,
        "Gutschrift Echtzeitüberweisung",
        "PAYPAL",
        "INSTANT TRANSFER",
    );
    // The bank breaks the line inside the word.
    let payout = booking(
        conn,
        giro,
        "2026-06-02",
        4_000,
        "Überweisungsgutschr.",
        paypal,
        "PP.1234.PP ABBUCHUNG VOM PAY PAL-KONTO EREF: 1000123",
    );
    let refund = booking(
        conn,
        giro,
        "2026-06-03",
        2_000,
        "Überweisungsgutschr.",
        paypal,
        ". Beispiel Laden, Ihr Einkauf bei Beispiel Laden/ABBUCHUNG VOM PAYPAL-KONTO",
    );
    let paid = booking(
        conn,
        giro,
        "2026-06-04",
        -3_000,
        "Lastschrift",
        paypal,
        "PP.1234.PP . Beispiel Laden, Ihr Einkauf bei Beispiel Laden",
    );
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        pairs(conn),
        [
            (instant, None, RULE_WALLET.to_owned()),
            (payout, None, RULE_WALLET.to_owned())
        ]
    );
    assert_eq!(pair_of(conn, refund), None);
    assert_eq!(pair_of(conn, paid), None);
    assert_eq!(income_and_spending(conn, 2026), (2_000, 3_000));
    assert_ne!(
        crate::joined::why(RULE_WALLET),
        crate::joined::why("unknown")
    );
    assert_ne!(
        crate::joined::why(RULE_WALLET),
        crate::joined::why(RULE_OWN_NAME_ALONE)
    );
}

#[test]
fn a_search_again_keeps_each_pair_its_id_and_time_and_the_owners_decisions() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    known_owner(conn, giro, savings);
    let out = booking(
        conn,
        giro,
        "2026-02-03",
        -7_500,
        "Umbuchung",
        "Tagesgeld",
        "",
    );
    booking(conn, savings, "2026-02-03", 7_500, "Gutschrift", "", "");
    booking(conn, giro, "2026-02-04", 6_000, "Gutschrift", OWNER, "");
    // A pair the owner took back.
    let undone_out = booking(
        conn,
        giro,
        "2026-02-05",
        -1_300,
        "Umbuchung",
        "Tagesgeld",
        "",
    );
    booking(conn, savings, "2026-02-05", 1_300, "Gutschrift", "", "");
    assert_eq!(find(conn, testing::t0()).unwrap(), 4);
    let undone: i64 = conn
        .query_row(
            "SELECT id FROM booking_pairs WHERE out_booking = ?1",
            [undone_out],
            |row| row.get(0),
        )
        .unwrap();
    assert!(undo(conn, undone, testing::t0()).unwrap());
    let rows = |conn: &Connection| -> Vec<PairRow> {
        conn.prepare("SELECT id, out_booking, in_booking, rule, decided_at, undone_at FROM booking_pairs ORDER BY id")
            .unwrap()
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap()
    };
    let before = rows(conn);
    let later: Timestamp = "2026-11-26T08:00:00Z".parse().unwrap();
    assert_eq!(find(conn, later).unwrap(), 0, "nothing is new");
    assert_eq!(rows(conn), before);
    assert_eq!(
        pair_of(conn, out).map(|(_, rule)| rule),
        Some(RULE_MARKED.to_owned())
    );
    assert_eq!(pair_of(conn, undone_out), None);
}

#[test]
fn the_owners_move_into_an_account_by_hand_takes_the_place_of_a_half_alone() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let (giro, savings) = accounts(conn);
    known_owner(conn, giro, savings);
    conn.execute(
        "INSERT INTO documents (sha256, file_type, kind, original_name, size_bytes, source, imported_at) VALUES (printf('%064d', 9), 'pdf', 'statement', 'a', 1, 'dialog', 'x')",
        [],
    )
    .unwrap();
    let document = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO statements (document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at) VALUES (?1, ?2, 'A', '2026-05-31', '2026-06-30', 100000, 91000, -9000, 'x')",
        params![document, giro],
    )
    .unwrap();
    let statement = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO bookings (account_id, statement_id, position, day, amount_cents, kind, other_side, purpose) VALUES (?1, ?2, 0, '2026-06-12', -9000, 'Überweisung', ?3, 'Sparplan')",
        params![giro, statement, OWNER],
    )
    .unwrap();
    let deposit = conn.last_insert_rowid();
    find(conn, testing::t0()).unwrap();
    assert_eq!(
        pair_of(conn, deposit),
        Some((None, RULE_OWN_NAME_ALONE.to_owned()))
    );
    let depot = crate::hand::create_account(
        conn,
        "Depot",
        crate::hand::HandKind::Cash,
        crate::money::Cents::new(0),
        jiff::civil::date(2026, 3, 1),
        testing::t0(),
    )
    .unwrap();
    crate::hand::move_to(conn, deposit, depot, testing::t0()).unwrap();
    find(conn, testing::t0()).unwrap();
    let (half, rule) = pair_of(conn, deposit).unwrap();
    assert!(half.is_some(), "the half on the account by hand");
    assert_eq!(rule, crate::hand::MOVE_RULE);
}
