//! The schema as numbered SQL files, embedded in the binary and applied in order.
//! A file is never edited after it was committed, a change is a new file.

use rusqlite::{Connection, OptionalExtension};

/// Every migration, numbered from 1 without gaps. `PRAGMA user_version` holds the last applied one.
pub const MIGRATIONS: &[(u32, &str)] = &[
    (1, include_str!("../../migrations/0001_settings.sql")),
    (2, include_str!("../../migrations/0002_documents.sql")),
    (3, include_str!("../../migrations/0003_intake_jobs.sql")),
    (4, include_str!("../../migrations/0004_pages.sql")),
    (5, include_str!("../../migrations/0005_kind_signals.sql")),
    (6, include_str!("../../migrations/0006_field_values.sql")),
    (7, include_str!("../../migrations/0007_e_invoices.sql")),
    (8, include_str!("../../migrations/0008_model_stage.sql")),
    (9, include_str!("../../migrations/0009_decisions.sql")),
    (10, include_str!("../../migrations/0010_names.sql")),
    (
        11,
        include_str!("../../migrations/0011_accounts_and_bookings.sql"),
    ),
    (12, include_str!("../../migrations/0012_csv_statements.sql")),
    (
        13,
        include_str!("../../migrations/0013_parties_and_categories.sql"),
    ),
    (14, include_str!("../../migrations/0014_moves.sql")),
    (15, include_str!("../../migrations/0015_links.sql")),
    (
        16,
        include_str!("../../migrations/0016_watched_folders.sql"),
    ),
    (17, include_str!("../../migrations/0017_downloads.sql")),
    (18, include_str!("../../migrations/0018_mailboxes.sql")),
    (19, include_str!("../../migrations/0019_mail_messages.sql")),
    (20, include_str!("../../migrations/0020_mail_text.sql")),
    (
        21,
        include_str!("../../migrations/0021_paypal_and_amazon.sql"),
    ),
    (22, include_str!("../../migrations/0022_category_by.sql")),
    (23, include_str!("../../migrations/0023_recurring_none.sql")),
    (
        24,
        include_str!("../../migrations/0024_hints_dismissed.sql"),
    ),
    (25, include_str!("../../migrations/0025_taxes.sql")),
    (26, include_str!("../../migrations/0026_chats.sql")),
    (
        27,
        include_str!("../../migrations/0027_order_needs_no_invoice.sql"),
    ),
    (28, include_str!("../../migrations/0028_search.sql")),
    (
        29,
        include_str!("../../migrations/0029_needs_no_document.sql"),
    ),
    (
        30,
        include_str!("../../migrations/0030_seen_files_taken.sql"),
    ),
    (
        31,
        include_str!("../../migrations/0031_booking_search_text.sql"),
    ),
    (32, include_str!("../../migrations/0032_chat_answers.sql")),
    (33, include_str!("../../migrations/0033_hand_bookings.sql")),
    (
        34,
        include_str!("../../migrations/0034_category_rule_keys.sql"),
    ),
    (
        35,
        include_str!("../../migrations/0035_booking_no_category.sql"),
    ),
    (
        36,
        include_str!("../../migrations/0036_party_name_by_owner.sql"),
    ),
    (
        37,
        include_str!("../../migrations/0037_kinds_of_accounts.sql"),
    ),
    (38, include_str!("../../migrations/0038_depot_values.sql")),
    (39, include_str!("../../migrations/0039_paid_by.sql")),
    (40, include_str!("../../migrations/0040_paid_outside.sql")),
    (41, include_str!("../../migrations/0041_mended_search.sql")),
    (
        42,
        include_str!("../../migrations/0042_recurring_none_codes.sql"),
    ),
    (43, include_str!("../../migrations/0043_depot_deposits.sql")),
    (44, include_str!("../../migrations/0044_tax_rules.sql")),
    (45, include_str!("../../migrations/0045_chat_thinking.sql")),
    (46, include_str!("../../migrations/0046_chat_found.sql")),
    (47, include_str!("../../migrations/0047_chat_model.sql")),
    (48, include_str!("../../migrations/0048_chat_way.sql")),
    (49, include_str!("../../migrations/0049_changes.sql")),
    (50, include_str!("../../migrations/0050_chat_depth.sql")),
    (51, include_str!("../../migrations/0051_chat_choices.sql")),
];

#[derive(Debug, thiserror::Error)]
#[error("Migration {number} schlug fehl")]
pub struct MigrationError {
    pub number: u32,
    #[source]
    pub source: rusqlite::Error,
}

pub fn applied(conn: &Connection) -> rusqlite::Result<u32> {
    conn.query_row("PRAGMA user_version", [], |row| row.get(0))
}

/// Applies each pending migration in a transaction of its own, so a failed one leaves nothing half done.
/// The foreign keys are off while the migrations run, so a migration can build a table anew that
/// others refer to (as SQLite recommends for a changed CHECK), and every migration must leave them
/// whole before it commits (`PRAGMA foreign_key_check`).
pub fn apply(conn: &mut Connection, migrations: &[(u32, &str)]) -> Result<(), MigrationError> {
    apply_then(conn, migrations, &|_, _| Ok(()))
}

/// What a migration needs done in the code before it counts as applied. It runs in the transaction of the migration
/// with its number, so a failure rolls both back.
pub type FollowUp = dyn Fn(u32, &Connection) -> rusqlite::Result<()>;

/// `apply`, with `follow_up` run after each migration in its transaction.
pub fn apply_then(
    conn: &mut Connection,
    migrations: &[(u32, &str)],
    follow_up: &FollowUp,
) -> Result<(), MigrationError> {
    let first = migrations.first().map_or(0, |(number, _)| *number);
    conn.pragma_update(None, "foreign_keys", "OFF")
        .map_err(|source| MigrationError {
            number: first,
            source,
        })?;
    let result = migrations
        .iter()
        .try_for_each(|&(number, sql)| apply_one(conn, number, sql, follow_up));
    conn.pragma_update(None, "foreign_keys", "ON")
        .map_err(|source| MigrationError {
            number: first,
            source,
        })?;
    result
}

fn apply_one(
    conn: &mut Connection,
    number: u32,
    sql: &str,
    follow_up: &FollowUp,
) -> Result<(), MigrationError> {
    let mut run = || -> rusqlite::Result<()> {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        follow_up(number, &tx)?;
        let broken: Option<String> = tx
            .query_row("PRAGMA foreign_key_check", [], |row| row.get(0))
            .optional()?;
        if let Some(table) = broken {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CONSTRAINT_FOREIGNKEY),
                Some(format!("foreign key broken in {table}")),
            ));
        }
        tx.pragma_update(None, "user_version", number)?;
        tx.commit()
    };
    run().map_err(|source| MigrationError { number, source })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_are_numbered_from_one_without_gaps() {
        for (index, (number, _)) in MIGRATIONS.iter().enumerate() {
            assert_eq!(*number as usize, index + 1);
        }
    }

    #[test]
    fn a_failing_migration_leaves_the_schema_as_it_was() {
        let mut conn = Connection::open_in_memory().unwrap();
        let broken = [(
            1,
            "CREATE TABLE a (x INTEGER) STRICT; CREATE TABLE broken (;",
        )];
        let error = apply(&mut conn, &broken).unwrap_err();
        assert_eq!(error.number, 1);
        assert_eq!(applied(&conn).unwrap(), 0);
        let tables: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
    }

    #[test]
    fn a_migration_whose_follow_up_fails_is_rolled_back_with_it() {
        let mut conn = Connection::open_in_memory().unwrap();
        let one = [(1, "CREATE TABLE a (x INTEGER) STRICT;")];
        let failing =
            |_: u32, _: &Connection| -> rusqlite::Result<()> { Err(rusqlite::Error::InvalidQuery) };
        let error = apply_then(&mut conn, &one, &failing).unwrap_err();
        assert_eq!(error.number, 1);
        assert_eq!(applied(&conn).unwrap(), 0);
        let tables: i64 = conn
            .query_row(
                "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(tables, 0);
    }

    fn before(number: u32) -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        let earlier: Vec<(u32, &str)> = MIGRATIONS
            .iter()
            .copied()
            .filter(|(own, _)| *own < number)
            .collect();
        apply(&mut conn, &earlier).unwrap();
        conn
    }

    fn only(number: u32) -> Vec<(u32, &'static str)> {
        MIGRATIONS
            .iter()
            .copied()
            .filter(|(own, _)| *own == number)
            .collect()
    }

    #[test]
    fn the_kinds_of_accounts_keep_every_account_and_booking() {
        let mut conn = before(37);
        conn.execute_batch(
            "INSERT INTO accounts (id, iban, bank, name, kind, opening_cents, opening_day, opening_source, created_at, by_hand)
             VALUES (1, 'DE89370400440532013000', 'Beispielbank eG', 'Beispielbank 3000', 'giro', 100000, '2026-01-01', 'statement', 'x', 0),
                    (2, NULL, NULL, 'Bargeld', 'cash', 5000, '2026-02-01', 'owner', 'x', 1),
                    (7, 'GB82WEST12345698765432', 'Beispielbank eG', 'Anteile', 'other', NULL, NULL, NULL, 'x', 0);
             INSERT INTO documents (id, sha256, file_type, kind, original_name, size_bytes, source, imported_at)
             VALUES (1, '0000000000000000000000000000000000000000000000000000000000000001', 'pdf', 'statement', 'a', 1, 'dialog', 'x');
             INSERT INTO statements (id, document_id, account_id, layout, opening_day, closing_day, opening_cents, closing_cents, bookings_cents, read_at)
             VALUES (1, 1, 1, 'A', '2026-01-01', '2026-01-31', 100000, 98000, -2000, 'x');
             INSERT INTO bookings (id, account_id, statement_id, position, day, amount_cents, kind, purpose)
             VALUES (1, 1, 1, 0, '2026-01-15', -2000, 'Buchung', ''), (2, 2, NULL, 0, '2026-02-03', -450, 'Von Hand', ''), (3, 7, NULL, 0, '2026-03-01', 16000, 'Buchung', '');",
        )
        .unwrap();

        apply(&mut conn, &only(37)).unwrap();

        assert_eq!(applied(&conn).unwrap(), 37);
        type Kept = (
            i64,
            Option<String>,
            String,
            String,
            Option<i64>,
            i64,
            String,
        );
        let accounts: Vec<Kept> = conn
            .prepare("SELECT id, iban, name, kind, opening_cents, by_hand, expects FROM accounts ORDER BY id")
            .unwrap()
            .query_map([], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                    row.get(6)?,
                ))
            })
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let kept = |id: i64,
                    iban: Option<&str>,
                    name: &str,
                    kind: &str,
                    opening: Option<i64>,
                    by_hand: i64,
                    expects: &str|
         -> Kept {
            (
                id,
                iban.map(str::to_owned),
                name.to_owned(),
                kind.to_owned(),
                opening,
                by_hand,
                expects.to_owned(),
            )
        };
        assert_eq!(
            accounts,
            [
                kept(
                    1,
                    Some("DE89370400440532013000"),
                    "Beispielbank 3000",
                    "giro",
                    Some(100_000),
                    0,
                    "statements"
                ),
                kept(2, None, "Bargeld", "cash", Some(5_000), 1, "none"),
                kept(
                    7,
                    Some("GB82WEST12345698765432"),
                    "Anteile",
                    "other",
                    None,
                    0,
                    "statements"
                ),
            ]
        );
        let bookings: Vec<(i64, i64, i64)> = conn
            .prepare("SELECT b.id, a.id, b.amount_cents FROM bookings b JOIN accounts a ON a.id = b.account_id ORDER BY b.id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(bookings, [(1, 1, -2_000), (2, 2, -450), (3, 7, 16_000)]);
        // The new kinds are allowed, an unknown one is not, and the next account takes the next id.
        conn.execute(
            "UPDATE accounts SET kind = 'shares', expects = 'none' WHERE id = 7",
            [],
        )
        .unwrap();
        assert!(
            conn.execute("UPDATE accounts SET kind = 'gold' WHERE id = 7", [])
                .is_err()
        );
        conn.execute(
            "INSERT INTO accounts (name, kind, created_at) VALUES ('Depot', 'depot', 'x')",
            [],
        )
        .unwrap();
        assert_eq!(conn.last_insert_rowid(), 8);
    }

    #[test]
    fn the_startsaldo_of_a_depot_becomes_its_first_value_once() {
        let mut conn = before(43);
        conn.execute_batch(
            "INSERT INTO accounts (id, name, kind, opening_cents, opening_day, opening_source, created_at, by_hand, expects)
             VALUES (1, 'Depot', 'depot', 150000, '2026-03-01', 'owner', 't', 1, 'none'),
                    (2, 'Bargeld', 'cash', 5000, '2026-03-01', 'owner', 't', 1, 'none'),
                    (3, 'Depot mit Buchung', 'depot', 7000, '2026-03-01', 'owner', 't', 1, 'none');
             INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, made_by)
             VALUES (3, 0, '2026-03-01', 100, 'Von Hand', '', 'owner');",
        )
        .unwrap();
        apply(&mut conn, &only(43)).unwrap();
        let openings: Vec<(i64, i64)> = conn
            .prepare("SELECT id, opening_cents FROM accounts ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(openings, [(1, 0), (2, 5000), (3, 7000)]);
        let values: Vec<(i64, String, i64)> = conn
            .prepare("SELECT account_id, day, cents FROM depot_values")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert_eq!(values, [(1, "2026-03-01".to_owned(), 150_000)]);
    }

    #[test]
    fn the_choices_of_before_become_choices_of_the_model_of_which_one_is_taken() {
        let mut conn = before(51);
        conn.execute_batch(
            r#"INSERT INTO chats (id, title, created_at) VALUES (1, 'Musik', 't');
             INSERT INTO chat_messages (id, chat_id, role, text, asked_at, choices)
             VALUES (1, 1, 'owner', 'Was ging an Musik?', 't', '[]'),
                    (2, 1, 'archive', 'Welche meinst du?', 't', '["A","B"]'),
                    (3, 1, 'archive', 'Antwort.', 't', '[]');"#,
        )
        .unwrap();
        apply(&mut conn, &only(51)).unwrap();
        let kept: Vec<(String, Option<String>, Option<String>)> = conn
            .prepare("SELECT choices, choosing, chosen FROM chat_messages ORDER BY id")
            .unwrap()
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let choices: Vec<crate::chat::Choice> = serde_json::from_str(&kept[1].0).unwrap();
        assert_eq!(
            choices,
            [
                crate::chat::Choice::by_the_model("A".into()),
                crate::chat::Choice::by_the_model("B".into())
            ]
        );
        assert_eq!(
            (kept[1].1.as_deref(), kept[1].2.as_deref()),
            (Some("one"), None)
        );
        for other in [&kept[0], &kept[2]] {
            assert_eq!((other.0.as_str(), other.1.as_deref()), ("[]", None));
        }
    }
}
