//! The halves of a move as the other modules meet them: whether a booking is one, the half the
//! app makes on an account without a statement, and what goes when a statement comes or goes.

use rusqlite::{Connection, OptionalExtension, params};

use super::ALONE;

/// Whether a booking is half of a move, so it counts as neither income nor spending.
pub fn is_move(conn: &Connection, booking: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM booking_pairs WHERE (out_booking = ?1 OR in_booking = ?1) AND undone_at IS NULL LIMIT 1",
            [booking],
            |_| Ok(true),
        )
        .optional()?
        .is_some())
}

/// A booking as its other half takes it over: the same day and words, the amount the other way.
pub(crate) struct Mirrored<'a> {
    pub day: &'a str,
    /// The amount of the booking itself, not of the half.
    pub cents: i64,
    pub kind: &'a str,
    pub other_side: Option<&'a str>,
    pub purpose: &'a str,
}

impl Mirrored<'_> {
    /// Makes the half on an account, marked with the rule that made it. Returns its id.
    pub(crate) fn store_on(
        &self,
        conn: &Connection,
        account: i64,
        made_by: &str,
    ) -> rusqlite::Result<i64> {
        conn.execute(
            "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, made_by)
         VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![account, self.day, -self.cents, self.kind, self.other_side, self.purpose, made_by],
        )?;
        Ok(conn.last_insert_rowid())
    }
}

/// A statement read for an account covers its days: a half the app made there before gives way
/// to the statement's own booking, and its move is found again. Returns how many went. A pair
/// the owner took back stays as that decision on the other booking alone, so the rules do not pair
/// it again.
pub fn give_way(
    conn: &Connection,
    account: i64,
    opening_day: &str,
    closing_day: &str,
) -> rusqlite::Result<usize> {
    let made: Vec<i64> = conn
        .prepare(&format!(
            "SELECT id FROM bookings WHERE account_id = ?1 AND {} AND day > ?2 AND day <= ?3",
            made_by_a_rule("")
        ))?
        .query_map(params![account, opening_day, closing_day], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in &made {
        // The undone pair keeps the other booking: as `in_booking` it is dropped, as `out_booking`
        // the other half takes its place.
        conn.execute(
            "UPDATE booking_pairs SET out_booking = coalesce(in_booking, out_booking), in_booking = NULL
             WHERE out_booking = ?1 AND undone_at IS NOT NULL AND in_booking IS NOT NULL",
            [id],
        )?;
        conn.execute(
            "UPDATE booking_pairs SET in_booking = NULL WHERE in_booking = ?1 AND undone_at IS NOT NULL",
            [id],
        )?;
        drop_made_half(conn, *id)?;
    }
    Ok(made.len())
}

/// The pairs of these bookings go, and with each the other half where the app made it by a rule:
/// a half without its pair would count as income or spending. The bookings are given as a
/// subquery of their ids with `?1`.
pub(crate) fn detach_pairs(conn: &Connection, of: &str, key: i64) -> rusqlite::Result<()> {
    let halves: Vec<i64> = conn
        .prepare(&format!(
            "SELECT b.id FROM booking_pairs p JOIN bookings b ON b.id IN (p.out_booking, p.in_booking)
             WHERE (p.out_booking IN {of} OR p.in_booking IN {of}) AND b.id NOT IN {of} AND {}",
            made_by_a_rule("b.")
        ))?
        .query_map([key], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // The cash half of the owner's "Umbuchung nach …" stays a move alone: without its pair it would count as income.
    let owners = format!(
        "(SELECT id FROM bookings WHERE made_by = '{}')",
        crate::hand::MOVE_RULE
    );
    conn.execute(
        &format!("UPDATE booking_pairs SET out_booking = in_booking, in_booking = NULL WHERE out_booking IN {of} AND in_booking IN {owners}"),
        [key],
    )?;
    conn.execute(
        &format!("UPDATE booking_pairs SET in_booking = NULL WHERE in_booking IN {of} AND out_booking IN {owners}"),
        [key],
    )?;
    conn.execute(
        &format!("DELETE FROM booking_pairs WHERE out_booking IN {of} OR in_booking IN {of}"),
        [key],
    )?;
    for half in halves {
        drop_made_half(conn, half)?;
    }
    Ok(())
}

/// Whether a booking is a half alone the app made of it by a rule: a move whose other account is
/// outside the archive. The owner's "Umbuchung nach …" and "Künftig immer" take its place.
pub(crate) fn is_alone(conn: &Connection, booking: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT 1 FROM booking_pairs WHERE out_booking = ?1 AND {} LIMIT 1",
                alone_pair("")
            ),
            [booking],
            |_| Ok(true),
        )
        .optional()?
        .is_some())
}

/// The condition on a pair `p` that is such a half alone, for a query that looks for free bookings.
pub(crate) fn alone_pair(p: &str) -> String {
    format!(
        "{p}in_booking IS NULL AND {p}undone_at IS NULL AND {p}rule IN ({})",
        rule_list(&ALONE)
    )
}

/// The half alone of a booking gives way to a move the owner makes of it.
pub(crate) fn release_alone(conn: &Connection, booking: i64) -> rusqlite::Result<usize> {
    conn.execute(
        &format!(
            "DELETE FROM booking_pairs WHERE out_booking = ?1 AND {}",
            alone_pair("")
        ),
        [booking],
    )
}

/// The condition on a booking (`b.` or none) for a half the app made by a rule, not one of the
/// owner's "Umbuchung nach …", which is the owner's and goes only with the owner's decision.
fn made_by_a_rule(of: &str) -> String {
    format!(
        "{of}made_by LIKE 'move.%' AND {of}made_by <> '{}'",
        crate::hand::MOVE_RULE
    )
}

/// Removes a half the app made with what still points at it: its pairs, the links and tax
/// assignments of it, and the owner's corrections lose it. A foreign key never refuses it.
fn drop_made_half(conn: &Connection, half: i64) -> rusqlite::Result<()> {
    for sql in [
        "DELETE FROM booking_pairs WHERE out_booking = ?1 OR in_booking = ?1",
        "DELETE FROM links WHERE booking_id = ?1",
        "DELETE FROM tax_assignments WHERE booking_id = ?1",
        "UPDATE corrections SET booking_id = NULL WHERE booking_id = ?1",
        "UPDATE bookings SET replaced_by = NULL WHERE replaced_by = ?1 AND id <> ?1",
        "DELETE FROM bookings WHERE id = ?1",
    ] {
        conn.execute(sql, [half])?;
    }
    Ok(())
}

pub(super) fn rule_list(rules: &[&str]) -> String {
    rules
        .iter()
        .map(|rule| format!("'{rule}'"))
        .collect::<Vec<_>>()
        .join(", ")
}
