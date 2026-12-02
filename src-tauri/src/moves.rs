//! Moves between own accounts (FA-28, #23): money moved from one own account to another changes
//! both balances and counts as neither income nor spending. Each move is a pair of bookings found
//! by a rule with a stable id, a decision that "Warum?" explains and "Rückgängig" takes back.

use std::collections::{BTreeSet, HashMap};

use jiff::civil::{Date, Weekday};
use jiff::{Timestamp, ToSpan};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

/// The purpose or other side names the IBAN of another own account.
pub const RULE_OWN_IBAN: &str = "move.own-iban:1";
/// The bank marks the booking as a move ("Umbuchung"), its other half is the same amount the
/// other way on the same day on another own account.
pub const RULE_MARKED: &str = "move.marked:1";
/// Out of one own account and the same amount into another of the same bank on the same day.
pub const RULE_SAME_DAY: &str = "move.same-day:1";
/// The bank marks the booking as a move between own accounts and the other account has no booking
/// for it in the archive, as for years before its statements (#108): the move counts as neither
/// income nor spending, a half without its other half. Made anew at each search, so the other half
/// read later takes its place.
pub const RULE_MARKED_ALONE: &str = "move.marked-alone:1";
/// Both halves stand in the archive on the same day and each speaks of the other: the other side is
/// the owner's full name, or the text names the IBAN of the other's account (#171).
pub const RULE_OWN_NAME: &str = "move.own-name:1";
/// The other side is the owner's full name and no other half stands in the archive: money from or
/// to an own account outside the archive, a half without its other half (#171, the owner's word of
/// 2026-12-02). Made anew at each search like `RULE_MARKED_ALONE`.
pub const RULE_OWN_NAME_ALONE: &str = "move.own-name-alone:1";
/// A payout of the owner's PayPal balance to the bank: a move from the wallet, a half without its
/// other half (#171, the owner's word of 2026-12-02). Made anew at each search.
pub const RULE_WALLET: &str = "move.wallet:1";

/// The rules that make a half without its other half. No booking is made for the account outside
/// the archive: the booking of the statement stays in the balance of its account as the bank
/// printed it, and as half of a pair it counts as neither income nor spending.
const ALONE: [&str; 3] = [RULE_MARKED_ALONE, RULE_OWN_NAME_ALONE, RULE_WALLET];
/// The rules whose pairs every search takes back and finds anew (#171): the pairs by amount or name,
/// which a statement read later may know better, and the halves alone. A pair by an own IBAN, the
/// owner's own moves and every pair taken back stay.
const FOUND_ANEW: [&str; 6] = [
    RULE_MARKED,
    RULE_SAME_DAY,
    RULE_OWN_NAME,
    RULE_MARKED_ALONE,
    RULE_OWN_NAME_ALONE,
    RULE_WALLET,
];
/// How many bank days (Monday to Friday) the two halves of a pair by an own IBAN may lie apart.
const BANK_DAYS_APART: i64 = 3;

/// What a booking the rules look at carries.
struct Candidate {
    id: i64,
    account: i64,
    day: String,
    value_day: Option<String>,
    amount: i64,
    kind: String,
    other_side: Option<String>,
    purpose: String,
    /// The bank of its account.
    bank: Option<String>,
    /// The other own accounts whose IBAN its other side or purpose names, in the order named.
    names: Vec<i64>,
    /// Whether the owner gave it a category of its own or none, or a document is linked to it: then
    /// it is what the owner or the link says, and no half alone is made of it.
    decided: bool,
}

pub(crate) fn ibans_in(text: &str) -> Vec<String> {
    // Every IBAN with a valid check sum, wherever it stands in the text.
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
/// share of the bank. Never a move, even when its purpose names an own IBAN (lesson of 1.0).
fn is_the_bank(bank: Option<&str>, other_side: Option<&str>) -> bool {
    let (Some(bank), Some(other)) = (bank, other_side) else {
        return false;
    };
    let (bank, other) = (crate::parties::fold(bank), crate::parties::fold(other));
    // At the start of the name, never inside it: "ING" is not the bank of "Kleingeld …" (#108).
    !bank.is_empty() && !other.is_empty() && (other.starts_with(&bank) || bank.starts_with(&other))
}

fn paired(conn: &Connection, booking: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT 1 FROM booking_pairs WHERE (out_booking = ?1 OR in_booking = ?1) AND undone_at IS NULL LIMIT 1",
            [booking],
            |_| Ok(true),
        )
        .optional()?
        .is_some())
}

/// A name as the names are compared: its words in lower case, sorted, so "Beispiel, Erika" is
/// "Erika Beispiel". Every word must agree, so a relative of the same family name is another name.
fn name_key(name: &str) -> Vec<String> {
    let mut words: Vec<String> = name
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.sort();
    words
}

/// The owner's full names as the moves know them (#171): the other sides the bank printed at least
/// twice on the bookings of pairs by an own IBAN, the surest rule, of two to four words of letters.
/// A pair by amount or by name tells no name, so no name ever proves itself, and a half the app
/// made tells none since it copies its other half.
pub(crate) fn owner_names(conn: &Connection) -> rusqlite::Result<Vec<Vec<String>>> {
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
        let is_name = (2..=4).contains(&key.len())
            && key
                .iter()
                .all(|word| word.chars().all(|c| c.is_alphabetic() || c == '-'));
        if is_name {
            *counts.entry(key).or_default() += 1;
        }
    }
    let mut names: Vec<Vec<String>> = counts
        .into_iter()
        .filter(|(_, count)| *count >= 2)
        .map(|(name, _)| name)
        .collect();
    names.sort();
    Ok(names)
}

/// How many bank days lie between two days, weekends left out. Counted no further than the rule
/// asks. None for a day that is none.
fn bank_days_apart(one: &str, other: &str) -> Option<i64> {
    let (one, other): (Date, Date) = (one.parse().ok()?, other.parse().ok()?);
    let (mut day, last) = if one <= other {
        (one, other)
    } else {
        (other, one)
    };
    let mut apart = 0;
    while day < last && apart <= BANK_DAYS_APART {
        day = day.checked_add(1.day()).ok()?;
        if !matches!(day.weekday(), Weekday::Saturday | Weekday::Sunday) {
            apart += 1;
        }
    }
    Some(apart)
}

/// Whether the bank names a booking a move by its kind or the start of its purpose.
fn marked(booking: &Candidate) -> bool {
    booking.kind.to_lowercase().contains("umbuchung")
        || booking.purpose.to_lowercase().starts_with("umbuchung")
}

/// Whether the bank names a booking a move between own accounts by its kind or its purpose (#108).
fn internal(booking: &Candidate) -> bool {
    booking.kind.to_lowercase().trim() == "umbuchung"
        || booking.purpose.to_lowercase().contains("interne umbuchung")
}

/// Whether a booking is a payout of the owner's PayPal balance to the bank (#171): money in from
/// PayPal whose purpose says "INSTANT TRANSFER", or begins with "ABBUCHUNG VOM PAYPAL-KONTO" after
/// PayPal's own reference. A purpose that begins with a shop ("…, Ihr Einkauf bei …") is a refund
/// and stays income. The bank breaks its lines inside words, so the text is compared without blanks.
fn from_wallet(booking: &Candidate) -> bool {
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

fn record(
    conn: &Connection,
    out: i64,
    into: Option<i64>,
    rule: &str,
    inputs: serde_json::Value,
    now: Timestamp,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO booking_pairs (out_booking, in_booking, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![out, into, rule, inputs.to_string(), now.to_string()],
    )?;
    Ok(conn.last_insert_rowid())
}

/// Makes the other half of a move on an own account that has no statement for its day: the same
/// amount the other way, marked as made by the rule.
fn make_half(
    conn: &Connection,
    booking: &Candidate,
    account: i64,
    rule: &str,
) -> rusqlite::Result<Option<i64>> {
    let covered: bool = conn
        .query_row(
            "SELECT 1 FROM statements WHERE account_id = ?1 AND opening_day < ?2 AND closing_day >= ?2 LIMIT 1",
            params![account, booking.day],
            |_| Ok(true),
        )
        .optional()?
        .is_some();
    if covered {
        // A statement of that account covers the day, so its own booking is the other half.
        return Ok(None);
    }
    conn.execute(
        "INSERT INTO bookings (account_id, position, day, amount_cents, kind, other_side, purpose, made_by)
         VALUES (?1, 0, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![account, booking.day, -booking.amount, booking.kind, booking.other_side, booking.purpose, rule],
    )?;
    Ok(Some(conn.last_insert_rowid()))
}

/// The rounds that pair two bookings of the same day, the surest first (#171).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Round {
    /// The other side is the owner's full name, and the other half speaks of this one.
    Name,
    /// The bank marks the booking as a move.
    Marked,
    /// The same amount on another account of the same bank.
    SameDay,
}

/// One search: every booking that counts, and which of them are half of no pair yet.
struct Search {
    /// By day and id.
    bookings: Vec<Candidate>,
    /// The places in `bookings` of each amount.
    by_amount: HashMap<i64, Vec<usize>>,
    /// The bookings in no pair, neither one that holds nor one taken back: a pair someone took
    /// back is not made again.
    free: BTreeSet<i64>,
    /// The owner's full names, known once the pairs by an own IBAN are found.
    names: Vec<Vec<String>>,
    made: usize,
}

impl Search {
    fn load(conn: &Connection) -> rusqlite::Result<Self> {
        let own: Vec<(i64, String)> = conn
            .prepare("SELECT id, iban FROM accounts WHERE iban IS NOT NULL")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut bookings: Vec<Candidate> = conn
            .prepare(
                "SELECT b.id, b.account_id, b.day, b.value_day, b.amount_cents, b.kind, b.other_side, b.purpose, a.bank,
                        b.category_id IS NOT NULL OR b.no_category = 1
                        OR EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
                 FROM bookings b JOIN accounts a ON a.id = b.account_id
                 WHERE b.replaced_by IS NULL AND b.made_by IS NULL ORDER BY b.day, b.id",
            )?
            .query_map([], |row| {
                Ok(Candidate {
                    id: row.get(0)?,
                    account: row.get(1)?,
                    day: row.get(2)?,
                    value_day: row.get(3)?,
                    amount: row.get(4)?,
                    kind: row.get(5)?,
                    other_side: row.get(6)?,
                    purpose: row.get(7)?,
                    bank: row.get(8)?,
                    names: Vec::new(),
                    decided: row.get(9)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let mut by_amount: HashMap<i64, Vec<usize>> = HashMap::new();
        for (at, booking) in bookings.iter_mut().enumerate() {
            let text = format!(
                "{} {}",
                booking.other_side.as_deref().unwrap_or(""),
                booking.purpose
            );
            for iban in ibans_in(&text) {
                let named = own
                    .iter()
                    .find(|(id, own)| *own == iban && *id != booking.account)
                    .map(|(id, _)| *id);
                if let Some(account) = named
                    && !booking.names.contains(&account)
                {
                    booking.names.push(account);
                }
            }
            by_amount.entry(booking.amount).or_default().push(at);
        }
        let mut search = Self {
            bookings,
            by_amount,
            free: BTreeSet::new(),
            names: Vec::new(),
            made: 0,
        };
        search.refresh(conn)?;
        Ok(search)
    }

    /// Reads again which bookings are half of no pair, after pairs were made outside the search.
    fn refresh(&mut self, conn: &Connection) -> rusqlite::Result<()> {
        let taken: BTreeSet<i64> = conn
            .prepare("SELECT out_booking FROM booking_pairs UNION SELECT in_booking FROM booking_pairs WHERE in_booking IS NOT NULL")?
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        self.free = self
            .bookings
            .iter()
            .map(|booking| booking.id)
            .filter(|id| !taken.contains(id))
            .collect();
        Ok(())
    }

    fn is_owner(&self, name: Option<&str>) -> bool {
        name.is_some_and(|name| self.names.contains(&name_key(name)))
    }

    /// Whether a rule may start from the booking: free, an amount, and not the bank's own booking.
    fn starts(&self, booking: &Candidate) -> bool {
        booking.amount != 0
            && self.free.contains(&booking.id)
            && !is_the_bank(booking.bank.as_deref(), booking.other_side.as_deref())
    }

    /// Whether `half` speaks of `booking` as its other half (#171): its other side is the owner's
    /// full name, or its text names the IBAN of the booking's account.
    fn speaks_of(&self, half: &Candidate, booking: &Candidate) -> bool {
        self.is_owner(half.other_side.as_deref()) || half.names.contains(&booking.account)
    }

    /// The free bookings on another account with the opposite amount that also fit `when`.
    fn opposite(&self, booking: &Candidate, when: impl Fn(&Candidate) -> bool) -> Vec<usize> {
        self.by_amount
            .get(&-booking.amount)
            .into_iter()
            .flatten()
            .copied()
            .filter(|at| {
                let other = &self.bookings[*at];
                other.account != booking.account && self.free.contains(&other.id) && when(other)
            })
            .collect()
    }

    /// Whether the pair is clear from the side of `half` too: it sees only `booking` on that day,
    /// or `booking` is the only one it sees that speaks of it.
    fn clear_from(&self, half: &Candidate, booking: &Candidate) -> bool {
        let seen: Vec<&Candidate> = self
            .by_amount
            .get(&booking.amount)
            .into_iter()
            .flatten()
            .map(|at| &self.bookings[*at])
            .filter(|other| {
                other.account != half.account
                    && other.day == booking.day
                    && self.free.contains(&other.id)
            })
            .collect();
        if seen.len() == 1 {
            return true;
        }
        let speaking: Vec<&&Candidate> = seen
            .iter()
            .filter(|other| self.speaks_of(other, half))
            .collect();
        matches!(speaking.as_slice(), [one] if one.id == booking.id)
    }

    /// The other half of `booking` among those found. One alone is it. Of several, the one that
    /// speaks of the booking wins (#171). Else several moves of one amount on one day, as when one
    /// money is split into equal parts (#108), pair in the order they were booked when as many go
    /// out of this account as come into the other (`split`). `both_sides` asks that the pair is
    /// clear from the other half too, which a named IBAN makes needless.
    fn pick(
        &self,
        booking: &Candidate,
        found: &[usize],
        both_sides: bool,
        split: bool,
    ) -> Option<usize> {
        let clear = |at: usize| !both_sides || self.clear_from(&self.bookings[at], booking);
        match found {
            [] => None,
            [one] => Some(*one).filter(|at| clear(*at)),
            [first, ..] => {
                let speaking: Vec<usize> = found
                    .iter()
                    .copied()
                    .filter(|at| self.speaks_of(&self.bookings[*at], booking))
                    .collect();
                if let [one] = speaking.as_slice() {
                    return Some(*one).filter(|at| clear(*at));
                }
                if !split {
                    return None;
                }
                let account = self.bookings[*first].account;
                let one_account = found.iter().all(|at| self.bookings[*at].account == account);
                let mine = self
                    .by_amount
                    .get(&booking.amount)
                    .into_iter()
                    .flatten()
                    .map(|at| &self.bookings[*at])
                    .filter(|other| {
                        other.account == booking.account
                            && other.day == booking.day
                            && self.free.contains(&other.id)
                    })
                    .count();
                (one_account && mine == found.len()).then_some(*first)
            }
        }
    }

    /// Records the pair of `booking` and its other half, which may be a half the app just made.
    fn pair(
        &mut self,
        conn: &Connection,
        at: usize,
        other: i64,
        rule: &str,
        mut inputs: serde_json::Value,
        now: Timestamp,
    ) -> rusqlite::Result<()> {
        let booking = &self.bookings[at];
        inputs["day"] = json!(booking.day);
        inputs["cents"] = json!(booking.amount.abs());
        let (id, out) = (booking.id, booking.amount < 0);
        let (out_booking, in_booking) = if out { (id, other) } else { (other, id) };
        record(conn, out_booking, Some(in_booking), rule, inputs, now)?;
        self.free.remove(&id);
        self.free.remove(&other);
        self.made += 1;
        Ok(())
    }

    /// The surest rule: the booking names the IBAN of another own account. Its other half is that
    /// account's booking of the opposite amount on the same day, else within `BANK_DAYS_APART`
    /// bank days or on the same value day (#171). Where that account has no booking for it and no
    /// statement for the day, the app makes the half.
    fn by_iban(&mut self, conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
        for at in 0..self.bookings.len() {
            let booking = &self.bookings[at];
            let Some(account) = booking.names.first().copied() else {
                continue;
            };
            if !self.starts(booking) {
                continue;
            }
            let same_day = self.opposite(booking, |other| {
                other.account == account && other.day == booking.day
            });
            let near = if same_day.is_empty() {
                self.opposite(booking, |other| {
                    other.account == account
                        && ((other.value_day.is_some() && other.value_day == booking.value_day)
                            || bank_days_apart(&other.day, &booking.day)
                                .is_some_and(|apart| apart <= BANK_DAYS_APART))
                })
            } else {
                Vec::new()
            };
            let found = self
                .pick(booking, &same_day, false, true)
                .or_else(|| self.pick(booking, &near, false, false))
                .map(|other| self.bookings[other].id);
            let other = match found {
                Some(other) => Some(other),
                // Several fit and none says which: no half is made beside them.
                None if !same_day.is_empty() || !near.is_empty() => None,
                None => make_half(conn, booking, account, RULE_OWN_IBAN)?,
            };
            if let Some(other) = other {
                self.pair(
                    conn,
                    at,
                    other,
                    RULE_OWN_IBAN,
                    json!({ "iban": "own", "account": account }),
                    now,
                )?;
            }
        }
        Ok(())
    }

    /// One round over the bookings still free, each with its other half of the same day.
    fn by_day(&mut self, conn: &Connection, round: Round, now: Timestamp) -> rusqlite::Result<()> {
        for at in 0..self.bookings.len() {
            let booking = &self.bookings[at];
            let begins = match round {
                Round::Name => self.is_owner(booking.other_side.as_deref()),
                Round::Marked => marked(booking),
                Round::SameDay => true,
            };
            if !begins || !self.starts(booking) {
                continue;
            }
            let found = self.opposite(booking, |other| {
                other.day == booking.day
                    && match round {
                        Round::Name => self.speaks_of(other, booking),
                        Round::Marked => true,
                        Round::SameDay => other.bank == booking.bank,
                    }
            });
            let Some(other) = self.pick(booking, &found, true, true) else {
                continue;
            };
            let (rule, inputs) = match round {
                Round::Name => (RULE_OWN_NAME, json!({ "name": "own" })),
                Round::Marked => (RULE_MARKED, json!({ "marked": booking.kind })),
                Round::SameDay => (RULE_SAME_DAY, json!({ "same_day": booking.day })),
            };
            let other = self.bookings[other].id;
            self.pair(conn, at, other, rule, inputs, now)?;
        }
        Ok(())
    }

    /// Last, the halves alone: what no rule found another half for and still is a move. The bank's
    /// own word first (#108), then a payout of the PayPal balance and money from or to the owner's
    /// own full name (#171), those two never against what the owner said of the booking.
    fn alone(&mut self, conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
        for at in 0..self.bookings.len() {
            let booking = &self.bookings[at];
            if !self.starts(booking) {
                continue;
            }
            let (rule, mut inputs) = if marked(booking) && internal(booking) {
                (RULE_MARKED_ALONE, json!({ "marked": booking.kind }))
            } else if booking.decided {
                continue;
            } else if from_wallet(booking) {
                (RULE_WALLET, json!({ "wallet": "paypal" }))
            } else if self.is_owner(booking.other_side.as_deref()) {
                (RULE_OWN_NAME_ALONE, json!({ "name": "own" }))
            } else {
                continue;
            };
            inputs["day"] = json!(booking.day);
            inputs["cents"] = json!(booking.amount.abs());
            let id = booking.id;
            record(conn, id, None, rule, inputs, now)?;
            self.free.remove(&id);
            self.made += 1;
        }
        Ok(())
    }
}

/// A pair as it stood before a search took it back, to give it its id and time again.
struct Before {
    id: i64,
    out: i64,
    into: Option<i64>,
    rule: String,
    decided_at: String,
}

fn rule_list(rules: &[&str]) -> String {
    rules
        .iter()
        .map(|rule| format!("'{rule}'"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Takes back the pairs every search finds anew and returns them as they stood.
fn take_back(conn: &Connection) -> rusqlite::Result<Vec<Before>> {
    let anew = rule_list(&FOUND_ANEW);
    let before: Vec<Before> = conn
        .prepare(&format!(
            "SELECT id, out_booking, in_booking, rule, decided_at FROM booking_pairs
             WHERE undone_at IS NULL AND rule IN ({anew}) ORDER BY id"
        ))?
        .query_map([], |row| {
            Ok(Before {
                id: row.get(0)?,
                out: row.get(1)?,
                into: row.get(2)?,
                rule: row.get(3)?,
                decided_at: row.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    conn.execute(
        &format!("DELETE FROM booking_pairs WHERE undone_at IS NULL AND rule IN ({anew})"),
        [],
    )?;
    Ok(before)
}

/// A pair found again as it stood keeps its id and the time it was first decided, so "Rückgängig"
/// in an open window still finds it. Returns how many were found again.
fn keep_identity(conn: &Connection, before: &[Before]) -> rusqlite::Result<usize> {
    let mut kept = 0;
    for pair in before {
        // The ids only grow (AUTOINCREMENT), so the id a pair had is free again.
        kept += conn.execute(
            "UPDATE booking_pairs SET id = ?1, decided_at = ?2
             WHERE out_booking = ?3 AND in_booking IS ?4 AND rule = ?5 AND undone_at IS NULL",
            params![pair.id, pair.decided_at, pair.out, pair.into, pair.rule],
        )?;
    }
    Ok(kept)
}

/// Finds every move among the bookings and records it. Returns how many pairs are new.
///
/// The pairs by amount or name and the halves alone are taken back and found anew with all
/// bookings (#171), so the order in which statements were read never matters. A pair by an own
/// IBAN, a move the owner made and every pair someone took back stay. The rules run in rounds over
/// all free bookings, the surest first: an own IBAN, the owner's full name, the bank's mark, the
/// same amount on the same day, then "Künftig immer" (#160) and last the halves alone.
pub fn find(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    // A savepoint, since the search runs inside the transaction of a stage and also on its own:
    // either way no search leaves the pairs half taken back.
    conn.execute_batch("SAVEPOINT moves_find")?;
    match find_whole(conn, now) {
        Ok(made) => {
            conn.execute_batch("RELEASE moves_find")?;
            Ok(made)
        }
        Err(error) => {
            let _ = conn.execute_batch("ROLLBACK TO moves_find; RELEASE moves_find");
            Err(error)
        }
    }
}

fn find_whole(conn: &Connection, now: Timestamp) -> rusqlite::Result<usize> {
    let before = take_back(conn)?;
    let mut search = Search::load(conn)?;
    search.by_iban(conn, now)?;
    // The names come from the pairs by an own IBAN, and a name breaks a tie among them.
    search.names = owner_names(conn)?;
    search.by_iban(conn, now)?;
    for round in [Round::Name, Round::Marked, Round::SameDay] {
        search.by_day(conn, round, now)?;
    }
    // What the owner made a rule of with "Künftig immer" (#160): a move between two own accounts
    // with statements stays what the rounds above found, and a half alone never takes its booking.
    let always = crate::depot::apply_rules(conn, now)?;
    search.refresh(conn)?;
    search.alone(conn, now)?;
    let kept = keep_identity(conn, &before)?;
    Ok((search.made + always).saturating_sub(kept))
}

/// Whether a booking is a half alone the app made of it by a rule: a move whose other account is
/// outside the archive. The owner's "Umbuchung nach …" and "Künftig immer" take its place.
pub(crate) fn is_alone(conn: &Connection, booking: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            &format!(
                "SELECT 1 FROM booking_pairs WHERE out_booking = ?1 AND in_booking IS NULL AND undone_at IS NULL AND rule IN ({}) LIMIT 1",
                rule_list(&ALONE)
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

/// A statement read for an account covers its days: a half the app made there before gives way
/// to the statement's own booking, and its move is found again (#23). Returns how many went. A pair
/// the owner took back stays as that decision on the other booking alone, so the rules do not pair
/// it again (#125).
pub fn give_way(
    conn: &Connection,
    account: i64,
    opening_day: &str,
    closing_day: &str,
) -> rusqlite::Result<usize> {
    let made: Vec<i64> = conn
        .prepare(&format!(
            "SELECT id FROM bookings WHERE account_id = ?1 AND {} AND day > ?2 AND day <= ?3",
            by_rule("")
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

/// The condition on a booking (`b.` or none) for a half the app made by a rule, not one of the
/// owner's "Umbuchung nach …" (#68), which is the owner's and goes only with the owner's decision.
fn by_rule(of: &str) -> String {
    format!(
        "{of}made_by LIKE 'move.%' AND {of}made_by <> '{}'",
        crate::hand::MOVE_RULE
    )
}

/// Removes a half the app made with what still points at it: its pairs, the links and tax
/// assignments of it, and the owner's corrections lose it. A foreign key never refuses it (#125).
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

/// The pairs of these bookings go, and with each the other half where the app made it by a rule:
/// a half without its pair would count as income or spending (#125). The bookings are given as a
/// subquery of their ids with `?1`.
pub(crate) fn detach_pairs(conn: &Connection, of: &str, key: i64) -> rusqlite::Result<()> {
    let halves: Vec<i64> = conn
        .prepare(&format!(
            "SELECT b.id FROM booking_pairs p JOIN bookings b ON b.id IN (p.out_booking, p.in_booking)
             WHERE (p.out_booking IN {of} OR p.in_booking IN {of}) AND b.id NOT IN {of} AND {}",
            by_rule("b.")
        ))?
        .query_map([key], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    // The cash half of the owner's "Umbuchung nach …" stays a move alone (#151): without its pair it counted as income.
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

/// Whether a booking is half of a move, so it counts as neither income nor spending.
pub fn is_move(conn: &Connection, booking: i64) -> rusqlite::Result<bool> {
    paired(conn, booking)
}

/// "Rückgängig": the pair is no move any more, and the rules do not pair those bookings again. A
/// half the app made stays for the record but counts no more (`replaced_by` itself).
pub fn undo(conn: &Connection, pair: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let row: Option<(i64, Option<i64>)> = tx
        .query_row(
            "SELECT out_booking, in_booking FROM booking_pairs WHERE id = ?1 AND undone_at IS NULL",
            [pair],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((out, into)) = row else {
        return Ok(false);
    };
    tx.execute(
        "UPDATE booking_pairs SET undone_at = ?2 WHERE id = ?1",
        params![pair, now.to_string()],
    )?;
    // A "Künftig immer" that came with this move ends with it (#160).
    crate::depot::end_rule_of(&tx, pair, now)?;
    for booking in [Some(out), into].into_iter().flatten() {
        let made: Option<String> = tx.query_row(
            "SELECT made_by FROM bookings WHERE id = ?1",
            [booking],
            |row| row.get(0),
        )?;
        if made.is_some() {
            tx.execute(
                "UPDATE bookings SET replaced_by = id WHERE id = ?1",
                [booking],
            )?;
        }
    }
    tx.commit()?;
    Ok(true)
}

#[cfg(test)]
mod tests;
