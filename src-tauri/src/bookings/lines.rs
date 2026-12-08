//! The words that name a booking or a document where a source or an entry stands for it.

use rusqlite::{Connection, OptionalExtension};

/// Its party, or the other side, and its day, "Beispiel Markt · 03.11.2026". A booking that no longer exists reads
/// "Buchung", a stored day that is none is written as it is stored.
pub fn booking_line(conn: &Connection, booking: i64) -> rusqlite::Result<String> {
    let found: Option<(Option<String>, Option<String>, String)> = conn
        .query_row(
            "SELECT p.name, b.other_side, b.day FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
            [booking],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )
        .optional()?;
    Ok(match found {
        None => "Buchung".to_owned(),
        Some((party, other, day)) => {
            let day = day
                .parse::<jiff::civil::Date>()
                .map_or(day.clone(), |day| day.strftime("%d.%m.%Y").to_string());
            match party.or(other) {
                Some(who) => format!("{who} · {day}"),
                None => day,
            }
        }
    })
}

/// "Dokument" for a document that no longer exists.
pub fn document_line(conn: &Connection, document: i64) -> rusqlite::Result<String> {
    Ok(conn
        .query_row(
            "SELECT coalesce(name, original_name) FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()?
        .unwrap_or_else(|| "Dokument".to_owned()))
}
