//! Statements of one account whose periods overlap: in the days a newer statement covers,
//! its bookings count and those of an older one give way, whether PDF or CSV
//! (knowledge/decision-statements.md, "The newer statement counts").
//!
//! Which booking counts is worked out anew for the whole account each time, so the order in which
//! the statements were read never matters.

use std::collections::{HashMap, HashSet};

use rusqlite::{Connection, params};

/// A statement with every booking printed on it. Its days are "yyyy-mm-dd", which sorts as text.
pub(crate) struct Covered {
    pub id: i64,
    layout: String,
    pub opening_day: String,
    pub closing_day: String,
    pub opening_cents: i64,
    pub closing_cents: i64,
    pub bookings: Vec<Printed>,
}

/// A booking as a statement printed it, with whom it gives way to now.
pub(crate) struct Printed {
    pub id: i64,
    day: String,
    pub amount: i64,
    other_side: Option<String>,
    purpose: String,
    replaced_by: Option<i64>,
}

impl Covered {
    /// The days the statement speaks for: after the day of its old balance up to its new one. Two
    /// statements of a bank's run that follow each other so share no day.
    fn inside(&self, day: &str) -> bool {
        self.opening_day.as_str() < day && day <= self.closing_day.as_str()
    }

    fn touches(&self, other: &Covered) -> bool {
        self.opening_day <= other.closing_day && other.opening_day <= self.closing_day
    }
}

/// The statements of an account, oldest first: by closing day, then in the order they were read.
pub(crate) fn load(conn: &Connection, account: i64) -> rusqlite::Result<Vec<Covered>> {
    let mut statements: Vec<Covered> = conn
        .prepare(
            "SELECT id, layout, opening_day, closing_day, opening_cents, closing_cents FROM statements WHERE account_id = ?1 ORDER BY closing_day, id",
        )?
        .query_map([account], |row| {
            Ok(Covered {
                id: row.get(0)?,
                layout: row.get(1)?,
                opening_day: row.get(2)?,
                closing_day: row.get(3)?,
                opening_cents: row.get(4)?,
                closing_cents: row.get(5)?,
                bookings: Vec::new(),
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let at: HashMap<i64, usize> = statements
        .iter()
        .enumerate()
        .map(|(at, statement)| (statement.id, at))
        .collect();
    let mut rows = conn.prepare(
        "SELECT statement_id, id, day, amount_cents, other_side, purpose, replaced_by FROM bookings
         WHERE account_id = ?1 AND statement_id IS NOT NULL ORDER BY statement_id, position, id",
    )?;
    let mut rows = rows.query([account])?;
    while let Some(row) = rows.next()? {
        let statement: i64 = row.get(0)?;
        if let Some(&at) = at.get(&statement) {
            statements[at].bookings.push(Printed {
                id: row.get(1)?,
                day: row.get(2)?,
                amount: row.get(3)?,
                other_side: row.get(4)?,
                purpose: row.get(5)?,
                replaced_by: row.get(6)?,
            });
        }
    }
    Ok(statements)
}

/// Which bookings give way, and to whom: a booking of an older statement on a day a newer one
/// speaks for gives way to its twin there (the same day and amount, the same other side and
/// purpose first, pair by pair), or to itself where the newer statement has none. A newer
/// statement may date a booking with the day of its old balance (a bank books it late): an older
/// statement's twin of it gives way too, the same text needed when both have one layout. The
/// statements come oldest first, as `load` gives them.
pub(crate) fn assign(statements: &[&Covered]) -> HashMap<i64, i64> {
    let mut replaced: HashMap<i64, i64> = HashMap::new();
    for (at, older) in statements.iter().enumerate().rev() {
        let newest_first: Vec<&Covered> = statements[at + 1..]
            .iter()
            .rev()
            .filter(|newer| newer.touches(older))
            .copied()
            .collect();
        if newest_first.is_empty() {
            continue;
        }
        let mut taken: HashSet<i64> = HashSet::new();
        let mut rest: Vec<&Printed> = older.bookings.iter().collect();
        for same_text in [true, false] {
            rest.retain(|booking| {
                let twin = newest_first
                    .iter()
                    .filter(|newer| {
                        newer.inside(&booking.day)
                            || (newer.opening_day == booking.day
                                && (same_text || newer.layout != older.layout))
                    })
                    .flat_map(|newer| newer.bookings.iter())
                    .find(|twin| {
                        twin.day == booking.day
                            && twin.amount == booking.amount
                            && (!same_text
                                || (twin.other_side == booking.other_side
                                    && twin.purpose == booking.purpose))
                            && !replaced.contains_key(&twin.id)
                            && !taken.contains(&twin.id)
                    });
                match twin {
                    Some(twin) => {
                        taken.insert(twin.id);
                        replaced.insert(booking.id, twin.id);
                        false
                    }
                    None => true,
                }
            });
        }
        for booking in rest {
            if newest_first.iter().any(|newer| newer.inside(&booking.day)) {
                replaced.insert(booking.id, booking.id);
            }
        }
    }
    replaced
}

/// Works out anew which bookings of an account's statements count and stores it. A booking that
/// gives way to a twin hands over what hangs on it. Returns how many bookings changed.
pub fn join(conn: &Connection, account: i64) -> rusqlite::Result<usize> {
    let statements = load(conn, account)?;
    let wanted = assign(&statements.iter().collect::<Vec<_>>());
    let mut changed = 0;
    for booking in statements.iter().flat_map(|statement| &statement.bookings) {
        let want = wanted.get(&booking.id).copied();
        if want == booking.replaced_by {
            continue;
        }
        // A booking that counted, or gave way to itself, hands over to the twin it gives way to now: one that
        // gave way to itself still holds its links and moves, and it does not count.
        if booking.replaced_by.is_none_or(|was| was == booking.id)
            && let Some(twin) = want
            && twin != booking.id
        {
            hand_over(conn, booking.id, twin)?;
        }
        conn.execute(
            "UPDATE bookings SET replaced_by = ?2 WHERE id = ?1",
            params![booking.id, want],
        )?;
        changed += 1;
    }
    Ok(changed)
}

/// `join` for every account with statements, once at each start, for an archive whose statements
/// were read before bookings gave way. Returns how many bookings changed.
pub fn join_all(conn: &Connection) -> rusqlite::Result<usize> {
    let accounts: Vec<i64> = conn
        .prepare("SELECT DISTINCT account_id FROM statements ORDER BY account_id")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut changed = 0;
    for account in accounts {
        changed += join(conn, account)?;
    }
    Ok(changed)
}

/// What hangs on a booking goes to its twin, so the owner's decisions survive which statement
/// counts: the documents linked to it, the move it is half of, the owner's corrections, its tax
/// assignment, its own category and "Braucht keinen Beleg". Where the twin already has a link to
/// the same document, a move, a tax assignment or a category, the twin's stays.
pub(crate) fn hand_over(conn: &Connection, from: i64, to: i64) -> rusqlite::Result<()> {
    move_what_hangs(conn, from, to)?;
    conn.execute(
        "UPDATE bookings SET
             category_id = CASE WHEN no_category = 1 THEN category_id ELSE coalesce(category_id, (SELECT category_id FROM bookings WHERE id = ?1)) END,
             needs_no_document = max(needs_no_document, (SELECT needs_no_document FROM bookings WHERE id = ?1)),
             no_category = CASE WHEN category_id IS NULL THEN max(no_category, (SELECT no_category FROM bookings WHERE id = ?1)) ELSE no_category END
         WHERE id = ?2",
        params![from, to],
    )?;
    Ok(())
}

/// `hand_over` for a booking that hands back what it held while it counted: it has the owner's
/// latest word, so its category and "Braucht keinen Beleg" win over the stale ones of the twin it
/// goes back to.
pub(crate) fn hand_back(conn: &Connection, from: i64, to: i64) -> rusqlite::Result<()> {
    move_what_hangs(conn, from, to)?;
    conn.execute(
        "UPDATE bookings SET
                 category_id = (SELECT category_id FROM bookings WHERE id = ?1),
                 needs_no_document = (SELECT needs_no_document FROM bookings WHERE id = ?1),
                 no_category = (SELECT no_category FROM bookings WHERE id = ?1)
             WHERE id = ?2",
        params![from, to],
    )?;
    Ok(())
}

fn move_what_hangs(conn: &Connection, from: i64, to: i64) -> rusqlite::Result<()> {
    // Only a live link of the twin stands in the way: an undone one would cost the document its
    // link for good.
    conn.execute(
        "UPDATE links SET booking_id = ?2 WHERE booking_id = ?1
         AND document_id NOT IN (SELECT document_id FROM links WHERE booking_id = ?2 AND undone_at IS NULL)",
        params![from, to],
    )?;
    conn.execute("DELETE FROM links WHERE booking_id = ?1", [from])?;
    conn.execute(
        "UPDATE booking_pairs SET
             out_booking = CASE WHEN out_booking = ?1 THEN ?2 ELSE out_booking END,
             in_booking = CASE WHEN in_booking = ?1 THEN ?2 ELSE in_booking END
         WHERE (out_booking = ?1 OR in_booking = ?1)
         AND NOT EXISTS (SELECT 1 FROM booking_pairs WHERE out_booking = ?2 OR in_booking = ?2)",
        params![from, to],
    )?;
    conn.execute(
        "UPDATE corrections SET booking_id = ?2 WHERE booking_id = ?1",
        params![from, to],
    )?;
    conn.execute(
        "UPDATE tax_assignments SET booking_id = ?2 WHERE booking_id = ?1
         AND NOT EXISTS (SELECT 1 FROM tax_assignments WHERE booking_id = ?2)",
        params![from, to],
    )?;
    Ok(())
}
