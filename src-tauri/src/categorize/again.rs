//! What an archive catches up on, each once at a start: the rules put above what the model gave,
//! and the parties the model is asked again with a better question.

use rusqlite::{Connection, OptionalExtension, Row, params};

use super::question::context_of;
use super::rules::{FEES, looks_like_fees, payment_service, rule_of};
use super::{Categories, categories};

const ASKED_AGAIN: &str = "categorize.asked_again";

/// The key ends in a number so that an archive asked under an older key is asked once more, with
/// "Einkäufe und Elektronik" in the list.
const OTHER_ASKED_AGAIN: &str = "categorize.other_asked_again.121";

/// The model chose it too often where it is meant as its last choice.
const OTHER: &str = "Sonstige Ausgaben";

/// A party the model was asked for, with the direction of most of its bookings.
struct Asked {
    id: i64,
    name: String,
    category: Option<i64>,
    mostly_incoming: bool,
}

impl Asked {
    fn with_category(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            category: row.get(2)?,
            mostly_incoming: row.get::<_, i64>(3)? > row.get::<_, i64>(4)?,
        })
    }

    fn without_category(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            category: None,
            mostly_incoming: row.get::<_, i64>(2)? > row.get::<_, i64>(3)?,
        })
    }

    fn rule(
        &self,
        conn: &Connection,
        categories: &Categories,
    ) -> rusqlite::Result<Option<Option<i64>>> {
        rule_of(conn, self.id, &self.name, self.mostly_incoming, categories)
    }
}

/// Puts the rules above what the model gave: a party the model categorized, or was asked for and
/// answered none, and a rule knows takes the rule's category, or none where it does not fit the
/// direction. The owner's choice is never touched, and a payment service loses the model's
/// category. Returns how many changed.
pub fn rules_over_model(conn: &Connection) -> rusqlite::Result<usize> {
    let categories = categories(conn)?;
    let fees = categories
        .iter()
        .find(|(_, name, _)| name == FEES)
        .map(|(id, _, _)| *id);
    let mut changed = 0;
    for party in answered_by_the_model(conn)? {
        changed += if payment_service(&party.name) {
            take_from_a_service(conn, &party)?
        } else if is_a_fee_of_no_bank(conn, &party, fees)? {
            forget_the_answer(conn, party.id)?
        } else {
            follow_the_rule(conn, &party, &categories)?
        };
    }
    Ok(changed)
}

fn answered_by_the_model(conn: &Connection) -> rusqlite::Result<Vec<Asked>> {
    conn.prepare(
        "SELECT p.id, p.name, p.category_id,
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents > 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents < 0)
             FROM parties p
             WHERE p.category_by = 'model' OR (p.category_by IS NULL AND p.category_asked_at IS NOT NULL)",
    )?
    .query_map([], Asked::with_category)?
    .collect()
}

/// A payment service gets no category of its own, also not one the model gave it. It stays asked.
fn take_from_a_service(conn: &Connection, party: &Asked) -> rusqlite::Result<usize> {
    if party.category.is_none() {
        return Ok(0);
    }
    conn.execute(
        "UPDATE parties SET category_id = NULL, category_by = NULL WHERE id = ?1 AND category_by = 'model'",
        [party.id],
    )
}

/// Whether the model gave the fees of a bank to a party that looks like no bank.
fn is_a_fee_of_no_bank(
    conn: &Connection,
    party: &Asked,
    fees: Option<i64>,
) -> rusqlite::Result<bool> {
    if party.category.is_none() || party.category != fees || party.name == crate::parties::BANK_FEE
    {
        return Ok(false);
    }
    let context = context_of(conn, party.id)?;
    Ok(!looks_like_fees(&context.name, &context.purposes))
}

/// The model's category and its mark of being asked go, so the next pass asks the party again.
fn forget_the_answer(conn: &Connection, party: i64) -> rusqlite::Result<usize> {
    conn.execute(
        "UPDATE parties SET category_id = NULL, category_by = NULL, category_asked_at = NULL
                     WHERE id = ?1 AND category_by = 'model'",
        [party],
    )
}

fn follow_the_rule(
    conn: &Connection,
    party: &Asked,
    categories: &Categories,
) -> rusqlite::Result<usize> {
    match party.rule(conn, categories)? {
        Some(chosen) if chosen != party.category => conn.execute(
            "UPDATE parties SET category_id = ?2, category_by = CASE WHEN ?2 IS NULL THEN NULL ELSE 'model' END
                 WHERE id = ?1 AND (category_by IS NULL OR category_by = 'model')",
            params![party.id, chosen],
        ),
        _ => Ok(0),
    }
}

/// Asks the model once again for every party it answered none for and no rule knows: its mark of
/// being asked is taken, once per archive, so the next pass asks it. Never a party the owner
/// chose, a payment service or a party only of moves between own accounts. Returns how many wait
/// to be asked.
pub fn ask_again_once(conn: &Connection) -> rusqlite::Result<usize> {
    once(conn, ASKED_AGAIN, || {
        let categories = categories(conn)?;
        let parties: Vec<Asked> = conn
            .prepare(
                "SELECT p.id, p.name,
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents > 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents < 0)
             FROM parties p
             WHERE p.category_by IS NULL AND p.category_id IS NULL AND p.category_asked_at IS NOT NULL
               AND EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL
                   AND NOT EXISTS (SELECT 1 FROM booking_pairs m
                       WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))",
            )?
            .query_map([], Asked::without_category)?
            .collect::<rusqlite::Result<_>>()?;
        let mut again = 0;
        for party in parties {
            if payment_service(&party.name) || party.rule(conn, &categories)?.is_some() {
                continue;
            }
            again += conn.execute(
                "UPDATE parties SET category_asked_at = NULL WHERE id = ?1 AND category_by IS NULL",
                [party.id],
            )?;
        }
        Ok(again)
    })
}

/// Asks the model once again for every party it put into "Sonstige Ausgaben" and no rule knows:
/// its category and its mark of being asked are taken, once per archive, so the next pass asks
/// it. Never a party the owner chose or a party only of moves between own accounts. Returns how
/// many wait to be asked.
pub fn ask_other_again_once(conn: &Connection) -> rusqlite::Result<usize> {
    once(conn, OTHER_ASKED_AGAIN, || {
        let categories = categories(conn)?;
        let parties: Vec<Asked> = conn
            .prepare(
                "SELECT p.id, p.name,
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents > 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents < 0)
             FROM parties p JOIN categories c ON c.id = p.category_id
             WHERE p.category_by = 'model' AND coalesce(c.rule_key, c.name) = ?1
               AND EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL
                   AND NOT EXISTS (SELECT 1 FROM booking_pairs m
                       WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))",
            )?
            .query_map([OTHER], Asked::without_category)?
            .collect::<rusqlite::Result<_>>()?;
        let mut again = 0;
        for party in parties {
            if party.rule(conn, &categories)?.is_none() {
                again += forget_the_answer(conn, party.id)?;
            }
        }
        Ok(again)
    })
}

/// Runs a step an archive takes once: never again when its mark stands in the settings.
fn once(
    conn: &Connection,
    mark: &str,
    step: impl FnOnce() -> rusqlite::Result<usize>,
) -> rusqlite::Result<usize> {
    if is_done(conn, mark)? {
        return Ok(0);
    }
    let changed = step()?;
    mark_done(conn, mark)?;
    Ok(changed)
}

pub(crate) fn is_done(conn: &Connection, mark: &str) -> rusqlite::Result<bool> {
    let done: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = ?1", [mark], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(done.is_some())
}

pub(crate) fn mark_done(conn: &Connection, mark: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [mark],
    )?;
    Ok(())
}
