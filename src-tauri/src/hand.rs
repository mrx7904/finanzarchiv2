//! Accounts without statements and their bookings by hand (#68, `spec/concept.md`: "Cash and accounts without
//! statements get bookings too"). Such an account is made by the owner and has no IBAN, so no statement can reach it
//! (`statements::account_of` finds an account by its IBAN), and only it takes bookings by hand. Nothing is doubled: a
//! payment the bank tells stays on the account of its statement, and money moved into cash is a move (FA-28).

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::money::Cents;

/// What `made_by` says of a booking the owner made.
pub const BY_OWNER: &str = "owner";
/// The rule of a move the owner made from a booking of a statement ("Umbuchung nach …").
pub const MOVE_RULE: &str = "move.owner:1";

#[derive(Debug, thiserror::Error)]
pub enum HandError {
    #[error("Bitte einen Namen eingeben.")]
    Name,
    #[error(
        "Ein Konto mit Kontoauszügen nimmt keine Buchung von Hand. Seine Buchungen kommen vom Auszug."
    )]
    HasStatements,
    #[error("Diese Buchung kommt von einem Kontoauszug und lässt sich nicht ändern.")]
    NotByHand,
    #[error("Ein Betrag von 0,00 € ist keine Buchung.")]
    Zero,
    #[error("Diese Änderung ist schon zurückgenommen.")]
    AlreadyUndone,
    #[error("Erst die spätere Änderung dieser Buchung zurücknehmen.")]
    LaterChange,
    #[error("Eine Umbuchung geht von einer Buchung eines Kontoauszugs in ein Konto ohne Auszüge.")]
    NoMove,
    #[error("Diese Buchung ist schon eine Umbuchung.")]
    AlreadyMoved,
    #[error(
        "Das Konto beginnt mit seinem Startsaldo am {0}. Eine Buchung davor zählt in keinem Stand."
    )]
    BeforeOpening(String),
    #[error("Ein Konto mit Kontoauszügen geht nur mit seinen Auszügen.")]
    NotRemovable,
    #[error("Nicht gefunden.")]
    NotFound,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// The kind of an account without statements.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandKind {
    Cash,
    /// A fund depot kept by hand (#160): its value is entered by the owner (`depot`).
    Depot,
    Other,
}

impl HandKind {
    fn code(self) -> &'static str {
        match self {
            HandKind::Cash => "cash",
            HandKind::Depot => "depot",
            HandKind::Other => "other",
        }
    }
}

/// "Konto anlegen …": an account without statements with its name and the balance it starts with on a day.
pub fn create_account(
    conn: &Connection,
    name: &str,
    kind: HandKind,
    opening: Cents,
    day: Date,
    now: Timestamp,
) -> Result<i64, HandError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(HandError::Name);
    }
    conn.execute(
        // No statement can ever reach it, so it expects none (#159).
        "INSERT INTO accounts (iban, bank, name, kind, opening_cents, opening_day, opening_source, created_at, by_hand, expects)
         VALUES (NULL, NULL, ?1, ?2, ?3, ?4, 'owner', ?5, 1, 'none')",
        params![name, kind.code(), opening.value(), day.to_string(), now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Whether the account is one without statements, the only kind that takes bookings by hand.
pub fn is_by_hand(conn: &Connection, account: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT by_hand FROM accounts WHERE id = ?1",
            [account],
            |row| row.get::<_, i64>(0),
        )
        .optional()?
        == Some(1))
}

/// Refuses a day before the opening of an account without statements (#127): its balance would never
/// hold the booking, while income and spending would.
fn after_opening(conn: &Connection, account: i64, day: Date) -> Result<(), HandError> {
    match crate::accounts::opening(conn, account)? {
        Some(opening) if day < opening.day => Err(HandError::BeforeOpening(
            opening.day.strftime("%d.%m.%Y").to_string(),
        )),
        _ => Ok(()),
    }
}

/// A booking by hand as the owner enters it: money in positive, money out negative.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Booking {
    pub day: String,
    pub cents: i64,
    pub party: String,
    pub purpose: String,
    pub category: Option<i64>,
}

fn validate(booking: &Booking) -> Result<Date, HandError> {
    if booking.cents == 0 {
        return Err(HandError::Zero);
    }
    booking.day.parse().map_err(|_| HandError::NotFound)
}

/// Writes the party, the category and the words of a booking by hand onto its row.
fn write(conn: &Connection, id: i64, booking: &Booking, now: Timestamp) -> Result<(), HandError> {
    let day = validate(booking)?;
    let party = crate::parties::party_of(conn, &booking.party, None, now)?;
    let other_side = Some(booking.party.trim()).filter(|text| !text.is_empty());
    conn.execute(
        // The dialog's category is the booking's own; "Keine" of the list before it ends (#151).
        "UPDATE bookings SET day = ?2, amount_cents = ?3, other_side = ?4, purpose = ?5, party_id = ?6, category_id = ?7, no_category = 0 WHERE id = ?1",
        params![id, day.to_string(), booking.cents, other_side, booking.purpose.trim(), party, booking.category],
    )?;
    Ok(())
}

/// A booking by hand on an account without statements.
pub fn add(
    conn: &Connection,
    account: i64,
    booking: &Booking,
    now: Timestamp,
) -> Result<i64, HandError> {
    if !is_by_hand(conn, account)? {
        return Err(HandError::HasStatements);
    }
    let day = validate(booking)?;
    after_opening(conn, account, day)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, purpose, made_by) VALUES (?1, 0, ?2, ?3, 'Von Hand', '', ?4)",
        params![account, day.to_string(), booking.cents, BY_OWNER],
    )?;
    let id = tx.last_insert_rowid();
    write(&tx, id, booking, now)?;
    tx.commit()?;
    Ok(id)
}

/// The booking as it stands, for a change to keep.
fn current(conn: &Connection, id: i64) -> Result<Booking, HandError> {
    let found = conn
        .query_row(
            "SELECT day, amount_cents, coalesce(other_side, ''), purpose, category_id, made_by, statement_id FROM bookings WHERE id = ?1",
            [id],
            |row| {
                Ok((
                    Booking {
                        day: row.get(0)?,
                        cents: row.get(1)?,
                        party: row.get(2)?,
                        purpose: row.get(3)?,
                        category: row.get(4)?,
                    },
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, Option<i64>>(6)?,
                ))
            },
        )
        .optional()?
        .ok_or(HandError::NotFound)?;
    match found {
        (booking, Some(made_by), None) if made_by == BY_OWNER => Ok(booking),
        _ => Err(HandError::NotByHand),
    }
}

fn record(
    conn: &Connection,
    id: i64,
    before: &Booking,
    removed: bool,
    now: Timestamp,
) -> Result<i64, HandError> {
    let before = serde_json::to_string(before).map_err(|_| HandError::NotFound)?;
    conn.execute(
        "INSERT INTO hand_changes (booking_id, before, removed, decided_at) VALUES (?1, ?2, ?3, ?4)",
        params![id, before, i64::from(removed), now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Changes a booking by hand; the change is a decision of the owner with "Rückgängig". Returns the change.
pub fn change(
    conn: &Connection,
    id: i64,
    booking: &Booking,
    now: Timestamp,
) -> Result<i64, HandError> {
    let before = current(conn, id)?;
    let account: i64 = conn.query_row(
        "SELECT account_id FROM bookings WHERE id = ?1",
        [id],
        |row| row.get(0),
    )?;
    // A booking made before #127 may stand before the opening; it can still be changed as long as its day stays (#151).
    let day = validate(booking)?;
    if booking.day != before.day {
        after_opening(conn, account, day)?;
    }
    let tx = conn.unchecked_transaction()?;
    write(&tx, id, booking, now)?;
    let change = record(&tx, id, &before, false, now)?;
    tx.commit()?;
    Ok(change)
}

/// Removes a booking by hand: it stays for the record and counts no more (`replaced_by` itself, as a half of a move
/// the app made does). Returns the change, which "Rückgängig" takes back.
pub fn remove(conn: &Connection, id: i64, now: Timestamp) -> Result<i64, HandError> {
    let before = current(conn, id)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE bookings SET replaced_by = id WHERE id = ?1", [id])?;
    let change = record(&tx, id, &before, true, now)?;
    tx.commit()?;
    Ok(change)
}

/// "Rückgängig" of a change or a removal: the booking stands as it was before it. Only the latest change of a booking
/// that still stands can be taken back, so no later change is lost silently.
pub fn undo(conn: &Connection, change: i64, now: Timestamp) -> Result<(), HandError> {
    let (id, before, removed, undone): (i64, String, i64, Option<String>) = conn
        .query_row(
            "SELECT booking_id, before, removed, undone_at FROM hand_changes WHERE id = ?1",
            [change],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .optional()?
        .ok_or(HandError::NotFound)?;
    if undone.is_some() {
        return Err(HandError::AlreadyUndone);
    }
    let later: bool = conn
        .query_row(
            "SELECT 1 FROM hand_changes WHERE booking_id = ?1 AND id > ?2 AND undone_at IS NULL LIMIT 1",
            params![id, change],
            |_| Ok(true),
        )
        .optional()?
        .is_some();
    if later {
        return Err(HandError::LaterChange);
    }
    let before: Booking = serde_json::from_str(&before).map_err(|_| HandError::NotFound)?;
    let tx = conn.unchecked_transaction()?;
    if removed == 1 {
        tx.execute("UPDATE bookings SET replaced_by = NULL WHERE id = ?1", [id])?;
    }
    write(&tx, id, &before, now)?;
    tx.execute(
        "UPDATE hand_changes SET undone_at = ?2 WHERE id = ?1",
        params![change, now.to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

/// A booking of a statement as a move takes it: day, amount, kind, other side, purpose, its statement.
type StatementBooking = (String, i64, String, Option<String>, String, Option<i64>);

/// "Umbuchung nach …": a booking of a statement moved money into an account without statements, such as cash taken
/// from the bank. The other half is made on that account and both are one move, so neither counts as income or
/// spending (FA-28); the booking of the statement stays as the bank printed it. Returns the pair, which `moves::undo`
/// takes back.
pub fn move_to(
    conn: &Connection,
    booking: i64,
    account: i64,
    now: Timestamp,
) -> Result<i64, HandError> {
    if !is_by_hand(conn, account)? {
        return Err(HandError::NoMove);
    }
    let found: Option<StatementBooking> = conn
        .query_row(
            "SELECT day, amount_cents, kind, other_side, purpose, statement_id FROM bookings WHERE id = ?1 AND replaced_by IS NULL",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)),
        )
        .optional()?;
    let Some((day, cents, kind, other_side, purpose, Some(_statement))) = found else {
        return Err(HandError::NoMove);
    };
    // A half alone the app made of the booking (#171) gives way: the owner says where the money went.
    if crate::moves::is_move(conn, booking)? && !crate::moves::is_alone(conn, booking)? {
        return Err(HandError::AlreadyMoved);
    }
    after_opening(conn, account, day.parse().map_err(|_| HandError::NotFound)?)?;
    let tx = conn.unchecked_transaction()?;
    crate::moves::release_alone(&tx, booking)?;
    tx.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, made_by) VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![account, day, -cents, kind, other_side, purpose, MOVE_RULE],
    )?;
    let half = tx.last_insert_rowid();
    let (out_booking, in_booking) = if cents < 0 {
        (booking, half)
    } else {
        (half, booking)
    };
    tx.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, ?3, '{}', ?4)",
        params![out_booking, in_booking, MOVE_RULE, now.to_string()],
    )?;
    let pair = tx.last_insert_rowid();
    tx.commit()?;
    Ok(pair)
}

/// What goes with an account without statements when it is removed: its bookings by hand and its moves. The booking of a
/// statement on the other side of a move stays, and counts again as the bank printed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removal {
    pub bookings: i64,
    pub moves: i64,
}

const OF_ACCOUNT: &str = "(SELECT id FROM bookings WHERE account_id = ?1)";

/// What `remove_account` would take with it, for the question before it.
pub fn removal_of(conn: &Connection, account: i64) -> Result<Removal, HandError> {
    if !is_by_hand(conn, account)? {
        return Err(HandError::NotRemovable);
    }
    Ok(conn.query_row(
        &format!(
            "SELECT (SELECT count(*) FROM bookings WHERE account_id = ?1 AND made_by = '{BY_OWNER}' AND replaced_by IS NULL),
                    (SELECT count(*) FROM booking_pairs WHERE undone_at IS NULL AND (out_booking IN {OF_ACCOUNT} OR in_booking IN {OF_ACCOUNT}))"
        ),
        [account],
        |row| Ok(Removal { bookings: row.get(0)?, moves: row.get(1)? }),
    )?)
}

/// Removes an account without statements with all it holds (#123): its bookings by hand and their changes, the halves
/// of its moves with the moves, the documents' links and the tax assignments of its bookings. An account with
/// statements is refused, it goes only with them.
pub fn remove_account(conn: &Connection, account: i64) -> Result<Removal, HandError> {
    let removal = removal_of(conn, account)?;
    let tx = conn.unchecked_transaction()?;
    for sql in [
        "DELETE FROM booking_pairs WHERE out_booking IN {of} OR in_booking IN {of}",
        "DELETE FROM links WHERE booking_id IN {of}",
        "DELETE FROM tax_assignments WHERE booking_id IN {of}",
        "DELETE FROM hand_changes WHERE booking_id IN {of}",
        // The values of a depot and the rules of "Künftig immer" into it (#160).
        "DELETE FROM depot_values WHERE account_id = ?1",
        "DELETE FROM move_rules WHERE account_id = ?1",
        "UPDATE corrections SET booking_id = NULL WHERE booking_id IN {of}",
        "UPDATE bookings SET replaced_by = NULL WHERE replaced_by IN {of}",
        "DELETE FROM bookings WHERE account_id = ?1",
        "DELETE FROM accounts WHERE id = ?1",
    ] {
        tx.execute(&sql.replace("{of}", OF_ACCOUNT), [account])?;
    }
    tx.commit()?;
    Ok(removal)
}

#[cfg(test)]
mod tests;
