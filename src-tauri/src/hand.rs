//! Accounts without statements and their bookings by hand (`spec/concept.md`: "Cash and accounts without
//! statements get bookings too"). Such an account is made by the owner and has no IBAN, so no statement can reach it
//! (`statements::account_of` finds an account by its IBAN), and only it takes bookings by hand. Nothing is doubled: a
//! payment the bank tells stays on the account of its statement, and money moved into cash is a move.

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::accounts::kinds::Kind;
use crate::money::Cents;

/// As `bookings.made_by` holds it.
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
    #[error("Bitte ein Datum wählen.")]
    Day,
    #[error("Der Tag dieser Buchung lässt sich nicht lesen.")]
    UnreadableDay,
    #[error("Diese Änderung lässt sich nicht lesen und nicht zurücknehmen.")]
    UnreadableChange,
    #[error("Nicht gefunden.")]
    NotFound,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum HandKind {
    Cash,
    /// A fund depot kept by hand: its value is entered by the owner (`depot`).
    Depot,
    Other,
}

impl HandKind {
    fn kind(self) -> Kind {
        match self {
            HandKind::Cash => Kind::Cash,
            HandKind::Depot => Kind::Depot,
            HandKind::Other => Kind::Other,
        }
    }
}

/// An account "Konto anlegen …" makes: its name, its kind and the balance it starts with on a day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewAccount<'a> {
    pub name: &'a str,
    pub kind: HandKind,
    pub opening: Cents,
    pub day: Date,
}

/// A seam of the tests: the account of `create_account` by its four parts.
#[cfg(test)]
pub fn account(name: &str, kind: HandKind, opening: Cents, day: Date) -> NewAccount<'_> {
    NewAccount {
        name,
        kind,
        opening,
        day,
    }
}

/// "Konto anlegen …": an account without statements. A depot starts with what it is worth, not with a balance: its
/// opening is zero and the amount is its first value on the day, so a deposit moved in later is counted once
/// (`depot::of`, knowledge/decision-statements.md).
pub fn create_account(
    conn: &Connection,
    account: &NewAccount<'_>,
    now: Timestamp,
) -> Result<i64, HandError> {
    let NewAccount {
        name,
        kind,
        opening,
        day,
    } = *account;
    let name = name.trim();
    if name.is_empty() {
        return Err(HandError::Name);
    }
    let first_value = (kind == HandKind::Depot && opening != Cents::ZERO).then_some(opening);
    let balance = if kind == HandKind::Depot {
        Cents::ZERO
    } else {
        opening
    };
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        // No statement can ever reach it, so it expects none.
        "INSERT INTO accounts (iban, bank, name, kind, opening_cents, opening_day, opening_source, created_at, by_hand, expects)
         VALUES (NULL, NULL, ?1, ?2, ?3, ?4, 'owner', ?5, 1, 'none')",
        params![name, kind.kind().code(), balance.value(), day.to_string(), now.to_string()],
    )?;
    let id = tx.last_insert_rowid();
    if let Some(worth) = first_value {
        tx.execute(
            "INSERT INTO depot_values (account_id, day, cents, source, entered_at) VALUES (?1, ?2, ?3, 'owner', ?4)",
            params![id, day.to_string(), worth.value(), now.to_string()],
        )?;
    }
    tx.commit()?;
    Ok(id)
}

/// Only an account without statements takes bookings by hand.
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

/// Refuses a day before the opening of an account without statements: its balance would never
/// hold the booking, while income and spending would.
fn after_opening(conn: &Connection, account: i64, day: Date) -> Result<(), HandError> {
    match crate::accounts::opening(conn, account)? {
        Some(opening) if day < opening.day => {
            Err(HandError::BeforeOpening(crate::days::german(opening.day)))
        }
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
    booking.day.parse().map_err(|_| HandError::Day)
}

fn write(conn: &Connection, id: i64, booking: &Booking, now: Timestamp) -> Result<(), HandError> {
    let day = validate(booking)?;
    let party = crate::parties::party_of(conn, &booking.party, None, now)?;
    let other_side = Some(booking.party.trim()).filter(|text| !text.is_empty());
    conn.execute(
        // The dialog's category is the booking's own, so a "Keine" chosen in the list ends here.
        "UPDATE bookings SET day = ?2, amount_cents = ?3, other_side = ?4, purpose = ?5, party_id = ?6, category_id = ?7, no_category = 0 WHERE id = ?1",
        params![id, day.to_string(), booking.cents, other_side, booking.purpose.trim(), party, booking.category],
    )?;
    Ok(())
}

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

/// Changes a booking by hand. Returns the change, which "Rückgängig" takes back.
pub fn change(
    conn: &Connection,
    id: i64,
    booking: &Booking,
    now: Timestamp,
) -> Result<i64, HandError> {
    let stood = Stood::of(conn, id)?;
    let account: i64 = conn.query_row(
        "SELECT account_id FROM bookings WHERE id = ?1",
        [id],
        |row| row.get(0),
    )?;
    // A booking of an older archive may stand before the opening. It can still be changed as long as its day stays.
    let day = validate(booking)?;
    if booking.day != stood.booking.day {
        after_opening(conn, account, day)?;
    }
    let tx = conn.unchecked_transaction()?;
    write(&tx, id, booking, now)?;
    let change = stood.record(&tx, Became::Changed, now)?;
    tx.commit()?;
    Ok(change)
}

/// Removes a booking by hand: it stays for the record and counts no more (`replaced_by` itself, as a half of a move
/// the app made does). Returns the change, which "Rückgängig" takes back.
pub fn remove(conn: &Connection, id: i64, now: Timestamp) -> Result<i64, HandError> {
    let stood = Stood::of(conn, id)?;
    let tx = conn.unchecked_transaction()?;
    tx.execute("UPDATE bookings SET replaced_by = id WHERE id = ?1", [id])?;
    let change = stood.record(&tx, Became::Removed, now)?;
    tx.commit()?;
    Ok(change)
}

/// A booking by hand as it stood before a change.
struct Stood {
    id: i64,
    booking: Booking,
}

enum Became {
    Changed,
    Removed,
}

impl Stood {
    /// Refuses a booking that is not the owner's own: one of a statement or one the app made.
    fn of(conn: &Connection, id: i64) -> Result<Self, HandError> {
        let (booking, made_by, statement) = conn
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
        if made_by.as_deref() == Some(BY_OWNER) && statement.is_none() {
            Ok(Self { id, booking })
        } else {
            Err(HandError::NotByHand)
        }
    }

    /// Returns the change.
    fn record(&self, conn: &Connection, became: Became, now: Timestamp) -> Result<i64, HandError> {
        let before = serde_json::to_string(&self.booking)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;
        let removed = i64::from(matches!(became, Became::Removed));
        conn.execute(
            "INSERT INTO hand_changes (booking_id, before, removed, decided_at) VALUES (?1, ?2, ?3, ?4)",
            params![self.id, before, removed, now.to_string()],
        )?;
        Ok(conn.last_insert_rowid())
    }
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
    let before: Booking = serde_json::from_str(&before).map_err(|_| HandError::UnreadableChange)?;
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

/// "Umbuchung nach …": a booking of a statement moved money into an account without statements, such as cash taken
/// from the bank. The other half is made on that account and both are one move, so neither counts as income or
/// spending. The booking of the statement stays as the bank printed it. Returns the pair, which `moves::undo`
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
    let Some(printed) = Printed::of(conn, booking)?.filter(|printed| printed.statement.is_some())
    else {
        return Err(HandError::NoMove);
    };
    // A half alone the app made of the booking gives way: the owner says where the money went.
    if crate::moves::is_move(conn, booking)? && !crate::moves::is_alone(conn, booking)? {
        return Err(HandError::AlreadyMoved);
    }
    let day = printed.day.parse().map_err(|_| HandError::UnreadableDay)?;
    after_opening(conn, account, day)?;
    let tx = conn.unchecked_transaction()?;
    crate::moves::release_alone(&tx, booking)?;
    let half = printed.mirrored().store_on(&tx, account, MOVE_RULE)?;
    let (out, into) = if printed.cents < 0 {
        (booking, half)
    } else {
        (half, booking)
    };
    let pair = crate::moves::Pair {
        out,
        into: Some(into),
        rule: MOVE_RULE,
        inputs: serde_json::json!({}),
    }
    .store(&tx, now)?;
    tx.commit()?;
    Ok(pair)
}

/// A booking that counts, as a move takes it.
struct Printed {
    day: String,
    cents: i64,
    kind: String,
    other_side: Option<String>,
    purpose: String,
    statement: Option<i64>,
}

impl Printed {
    fn of(conn: &Connection, booking: i64) -> rusqlite::Result<Option<Self>> {
        conn.query_row(
            "SELECT day, amount_cents, kind, other_side, purpose, statement_id FROM bookings WHERE id = ?1 AND replaced_by IS NULL",
            [booking],
            |row| {
                Ok(Self {
                    day: row.get(0)?,
                    cents: row.get(1)?,
                    kind: row.get(2)?,
                    other_side: row.get(3)?,
                    purpose: row.get(4)?,
                    statement: row.get(5)?,
                })
            },
        )
        .optional()
    }

    fn mirrored(&self) -> crate::moves::Mirrored<'_> {
        crate::moves::Mirrored {
            day: &self.day,
            cents: self.cents,
            kind: &self.kind,
            other_side: self.other_side.as_deref(),
            purpose: &self.purpose,
        }
    }
}

/// What goes with an account without statements when it is removed: its bookings by hand and its moves. The booking of a
/// statement on the other side of a move stays, and counts again as the bank printed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Removal {
    pub bookings: i64,
    pub moves: i64,
}

const OF_ACCOUNT: &str = "(SELECT id FROM bookings WHERE account_id = ?1)";

/// What `remove_account` would take with it, for the question before it. Refuses an account with statements.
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

/// Removes an account without statements with all it holds: its bookings by hand and their changes, the halves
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
        // The values of a depot, its "Nein" to proposed deposits and the rules of "Künftig immer" into it.
        "DELETE FROM depot_values WHERE account_id = ?1",
        "DELETE FROM depot_declined WHERE account_id = ?1",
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
