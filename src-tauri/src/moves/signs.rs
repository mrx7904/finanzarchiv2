//! What a booking says of itself: the IBANs it names, whether the bank marks it a move, whether
//! it is a payout of the wallet, and whose name stands on it.

use std::collections::HashMap;
use std::ops::RangeInclusive;

use jiff::ToSpan;
use jiff::civil::{Date, Weekday};
use rusqlite::Connection;

use super::RULE_OWN_IBAN;
use super::search::Candidate;

/// The two halves of a pair by an own IBAN may lie this far apart, in days from Monday to Friday.
pub(super) const MAX_BANK_DAYS_APART: i64 = 3;
const WORDS_OF_A_PERSONS_NAME: RangeInclusive<usize> = 2..=4;
/// A name printed once may be anyone's.
const MIN_TIMES_PRINTED: usize = 2;

/// The owner's full names as the moves know them: the other sides the bank printed several
/// times on the bookings of pairs by an own IBAN, the surest rule, of a few words of letters.
/// A pair by amount or by name tells no name, so no name ever proves itself, and a half the app
/// made tells none, as it copies its other half.
pub(super) fn owner_names(conn: &Connection) -> rusqlite::Result<Vec<Vec<String>>> {
    let sides: Vec<String> = conn
        .prepare(
            "SELECT b.other_side FROM bookings b
             JOIN booking_pairs m ON (m.out_booking = b.id OR m.in_booking = b.id)
             WHERE m.undone_at IS NULL AND m.rule = ?1 AND b.made_by IS NULL AND b.other_side IS NOT NULL",
        )?
        .query_map([RULE_OWN_IBAN], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut counts: HashMap<Vec<String>, usize> = HashMap::new();
    for side in sides {
        let key = name_key(&side);
        let is_name = WORDS_OF_A_PERSONS_NAME.contains(&key.len())
            && key
                .iter()
                .all(|word| word.chars().all(|c| c.is_alphabetic() || c == '-'));
        if is_name {
            *counts.entry(key).or_default() += 1;
        }
    }
    let mut names: Vec<Vec<String>> = counts
        .into_iter()
        .filter(|(_, count)| *count >= MIN_TIMES_PRINTED)
        .map(|(name, _)| name)
        .collect();
    names.sort();
    Ok(names)
}

/// Every IBAN with a valid check sum in the other side and the purpose of a booking, wherever it
/// stands.
pub(crate) fn ibans_of(other_side: Option<&str>, purpose: &str) -> Vec<String> {
    ibans_in(&format!("{} {purpose}", other_side.unwrap_or("")))
}

fn ibans_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(iban) = crate::readers::parse::iban(rest) {
        let compact: String = iban.chars().filter(|c| !c.is_whitespace()).collect();
        let Some(at) = rest.find(&iban) else { break };
        rest = &rest[at + iban.len()..];
        found.push(compact);
    }
    found
}

/// Whether the other side of a booking is the bank of its account itself: a fee, a dividend of a
/// share of the bank. Never a move, even when its purpose names an own IBAN.
pub(super) fn is_the_bank(bank: Option<&str>, other_side: Option<&str>) -> bool {
    let (Some(bank), Some(other)) = (bank, other_side) else {
        return false;
    };
    let (bank, other) = (crate::parties::fold(bank), crate::parties::fold(other));
    // At the start of the name, never inside it: "ING" is not the bank of "Kleingeld …".
    !bank.is_empty() && !other.is_empty() && (other.starts_with(&bank) || bank.starts_with(&other))
}

/// Whether the bank names a booking a move by its kind or the start of its purpose.
pub(super) fn is_marked_a_move(booking: &Candidate) -> bool {
    booking.kind.to_lowercase().contains("umbuchung")
        || booking.purpose.to_lowercase().starts_with("umbuchung")
}

/// Whether the bank names a booking a move between own accounts by its kind or its purpose.
pub(super) fn is_marked_internal(booking: &Candidate) -> bool {
    booking.kind.to_lowercase().trim() == "umbuchung"
        || booking.purpose.to_lowercase().contains("interne umbuchung")
}

/// Whether a booking is a payout of the owner's PayPal balance to the bank: money in from
/// PayPal whose purpose says "INSTANT TRANSFER", or begins with "ABBUCHUNG VOM PAYPAL-KONTO" after
/// PayPal's own reference. A purpose that begins with a shop ("…, Ihr Einkauf bei …") is a refund
/// and stays income. The bank breaks its lines inside words, so the text is compared without blanks.
pub(super) fn from_wallet(booking: &Candidate) -> bool {
    let from_paypal = booking
        .other_side
        .as_deref()
        .unwrap_or_default()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_alphabetic())
        .collect::<String>()
        .starts_with("paypal");
    if booking.amount <= 0 || !from_paypal {
        return false;
    }
    let compact: String = booking
        .purpose
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let after_reference = compact
        .strip_prefix("pp.")
        .and_then(|rest| {
            rest.trim_start_matches(|c: char| c.is_ascii_digit())
                .strip_prefix(".pp")
        })
        .unwrap_or(compact.as_str())
        .trim_start_matches('/');
    compact.contains("instanttransfer") || after_reference.starts_with("abbuchungvompaypal-konto")
}

/// How many bank days lie between two days, weekends left out. Counted no further than the rule
/// asks. None for a day that is none.
pub(super) fn bank_days_apart(one: &str, other: &str) -> Option<i64> {
    let (one, other): (Date, Date) = (one.parse().ok()?, other.parse().ok()?);
    let (mut day, last) = if one <= other {
        (one, other)
    } else {
        (other, one)
    };
    let mut apart = 0;
    while day < last && apart <= MAX_BANK_DAYS_APART {
        day = day.checked_add(1.day()).ok()?;
        if !matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) {
            apart += 1;
        }
    }
    Some(apart)
}

/// A name as the names are compared: its words in lower case, sorted, so "Beispiel, Erika" is
/// "Erika Beispiel". Every word must agree, so a relative of the same family name is another name.
pub(super) fn name_key(name: &str) -> Vec<String> {
    let mut words: Vec<String> = name
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.sort();
    words
}
