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
