//! One search for moves: every booking that counts, and the rounds that pair them, the surest
//! first.

use std::collections::{BTreeSet, HashMap};

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use super::halves::Mirrored;
use super::signs::{
    MAX_BANK_DAYS_APART, bank_days_apart, from_wallet, ibans_of, is_marked_a_move,
    is_marked_internal, is_the_bank, name_key,
};
use super::{
    Pair, RULE_MARKED, RULE_MARKED_ALONE, RULE_OWN_IBAN, RULE_OWN_NAME, RULE_OWN_NAME_ALONE,
    RULE_SAME_DAY, RULE_WALLET,
};

/// The rounds that pair two bookings of the same day, the surest first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Round {
    /// The other side is the owner's full name, and the other half speaks of this one.
    Name,
    /// The bank marks the booking as a move.
    Marked,
    /// The same amount on another account of the same bank.
    SameDay,
}

pub(super) struct Search {
    /// By day and id.
    bookings: Vec<Candidate>,
    /// The places in `bookings` of each amount.
    by_amount: HashMap<i64, Vec<usize>>,
    /// The bookings in no pair, neither one that holds nor one taken back: a pair someone took
    /// back is not made again.
    free: BTreeSet<i64>,
    /// Empty until the pairs by an own IBAN are found, which tell them.
    pub(super) owner_names: Vec<Vec<String>>,
    pub(super) made: usize,
    now: Timestamp,
}

/// What a booking the rules look at carries.
pub(super) struct Candidate {
    id: i64,
    account: i64,
    pub(super) day: String,
    value_day: Option<String>,
    pub(super) amount: i64,
    pub(super) kind: String,
    pub(super) other_side: Option<String>,
    pub(super) purpose: String,
    bank: Option<String>,
    /// The other own accounts whose IBAN its other side or purpose names, in the order named.
    names_accounts: Vec<i64>,
    /// Whether the owner gave it a category of its own or none, or a document is linked to it: then
    /// it is what the owner or the link says, and no half alone is made of it.
    said_by_the_owner: bool,
}

/// The rule a pair is made by, with what it saw.
struct Reason {
    rule: &'static str,
    inputs: serde_json::Value,
}

impl Search {
    pub(super) fn load(conn: &Connection, now: Timestamp) -> rusqlite::Result<Self> {
        let own_ibans: Vec<(i64, String)> = conn
            .prepare("SELECT id, iban FROM accounts WHERE iban IS NOT NULL")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let mut bookings = candidates(conn)?;
        let mut by_amount: HashMap<i64, Vec<usize>> = HashMap::new();
        for (at, booking) in bookings.iter_mut().enumerate() {
            for iban in ibans_of(booking.other_side.as_deref(), &booking.purpose) {
                let named = own_ibans
                    .iter()
                    .find(|(account, own)| *own == iban && *account != booking.account)
                    .map(|(account, _)| *account);
                if let Some(account) = named
                    && !booking.names_accounts.contains(&account)
                {
                    booking.names_accounts.push(account);
                }
            }
            by_amount.entry(booking.amount).or_default().push(at);
        }
        let mut search = Self {
            bookings,
            by_amount,
            free: BTreeSet::new(),
            owner_names: Vec::new(),
            made: 0,
            now,
        };
        search.refresh(conn)?;
        Ok(search)
    }

    /// Reads again which bookings are half of no pair, after pairs were made outside the search.
    pub(super) fn refresh(&mut self, conn: &Connection) -> rusqlite::Result<()> {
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

    /// The surest rule: the booking names the IBAN of another own account. Its other half is that
    /// account's booking of the opposite amount on the same day, else within `MAX_BANK_DAYS_APART`
    /// bank days or on the same value day. Where that account has no booking for it and no
    /// statement for the day, the half is made here.
    pub(super) fn by_iban(&mut self, conn: &Connection) -> rusqlite::Result<()> {
        for at in 0..self.bookings.len() {
            let booking = &self.bookings[at];
            let Some(account) = booking.names_accounts.first().copied() else {
                continue;
            };
            if !self.may_start(booking) {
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
                                .is_some_and(|apart| apart <= MAX_BANK_DAYS_APART))
                })
            } else {
                Vec::new()
            };
            // The named IBAN makes it needless to ask whether the pair is clear from the other half.
            let found = self
                .the_one(booking, &same_day)
                .or_else(|| self.first_of_equal_parts(booking, &same_day))
                .or_else(|| self.the_one(booking, &near))
                .map(|other| self.bookings[other].id);
            let other = match found {
                Some(other) => Some(other),
                // Several fit and none says which: no half is made beside them.
                None if !same_day.is_empty() || !near.is_empty() => None,
                None => make_half(conn, booking, account, RULE_OWN_IBAN)?,
            };
            if let Some(other) = other {
                let reason = Reason {
                    rule: RULE_OWN_IBAN,
                    inputs: json!({ "iban": "own", "account": account }),
                };
                self.pair(conn, at, Some(other), reason)?;
            }
        }
        Ok(())
    }

    /// One round over the bookings still free, each with its other half of the same day.
    pub(super) fn by_day(&mut self, conn: &Connection, round: Round) -> rusqlite::Result<()> {
        for at in 0..self.bookings.len() {
            let booking = &self.bookings[at];
            let begins = match round {
                Round::Name => self.is_owner(booking.other_side.as_deref()),
                Round::Marked => is_marked_a_move(booking),
                Round::SameDay => true,
            };
            if !begins || !self.may_start(booking) {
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
            let other = match self.the_one(booking, &found) {
                Some(other) => {
                    Some(other).filter(|at| self.clear_from(&self.bookings[*at], booking))
                }
                None => self.first_of_equal_parts(booking, &found),
            };
            let Some(other) = other else {
                continue;
            };
            let reason = match round {
                Round::Name => Reason {
                    rule: RULE_OWN_NAME,
                    inputs: json!({ "name": "own" }),
                },
                Round::Marked => Reason {
                    rule: RULE_MARKED,
                    inputs: json!({ "marked": booking.kind }),
                },
                Round::SameDay => Reason {
                    rule: RULE_SAME_DAY,
                    inputs: json!({ "same_day": booking.day }),
                },
            };
            let other = self.bookings[other].id;
            self.pair(conn, at, Some(other), reason)?;
        }
        Ok(())
    }

    /// Last, the halves alone: what no rule found another half for and still is a move. The bank's
    /// own word first, then a payout of the PayPal balance and money from or to the owner's
    /// own full name, those two never against what the owner said of the booking.
    pub(super) fn alone(&mut self, conn: &Connection) -> rusqlite::Result<()> {
        for at in 0..self.bookings.len() {
            let booking = &self.bookings[at];
            if !self.may_start(booking) {
                continue;
            }
            let reason = if is_marked_a_move(booking) && is_marked_internal(booking) {
                Reason {
                    rule: RULE_MARKED_ALONE,
                    inputs: json!({ "marked": booking.kind }),
                }
            } else if booking.said_by_the_owner {
                continue;
            } else if from_wallet(booking) {
                Reason {
                    rule: RULE_WALLET,
                    inputs: json!({ "wallet": "paypal" }),
                }
            } else if self.is_owner(booking.other_side.as_deref()) {
                Reason {
                    rule: RULE_OWN_NAME_ALONE,
                    inputs: json!({ "name": "own" }),
                }
            } else {
                continue;
            };
            self.pair(conn, at, None, reason)?;
        }
        Ok(())
    }

    fn is_owner(&self, name: Option<&str>) -> bool {
        name.is_some_and(|name| self.owner_names.contains(&name_key(name)))
    }

    /// Whether a rule may start from the booking: free, an amount, and not the bank's own booking.
    fn may_start(&self, booking: &Candidate) -> bool {
        booking.amount != 0
            && self.free.contains(&booking.id)
            && !is_the_bank(booking.bank.as_deref(), booking.other_side.as_deref())
    }

    /// Whether `half` speaks of `booking` as its other half: its other side is the owner's
    /// full name, or its text names the IBAN of the booking's account.
    fn speaks_of(&self, half: &Candidate, booking: &Candidate) -> bool {
        self.is_owner(half.other_side.as_deref()) || half.names_accounts.contains(&booking.account)
    }

    fn free_on_the_day<'a>(
        &'a self,
        amount: i64,
        day: &'a str,
    ) -> impl Iterator<Item = &'a Candidate> {
        self.by_amount
            .get(&amount)
            .into_iter()
            .flatten()
            .map(|at| &self.bookings[*at])
            .filter(move |other| other.day == day && self.free.contains(&other.id))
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
            .free_on_the_day(booking.amount, &booking.day)
            .filter(|other| other.account != half.account)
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

    /// The other half of `booking` among those found: one alone is it, and of several the one
    /// that speaks of the booking.
    fn the_one(&self, booking: &Candidate, found: &[usize]) -> Option<usize> {
        if let [one] = found {
            return Some(*one);
        }
        let speaking: Vec<usize> = found
            .iter()
            .copied()
            .filter(|at| self.speaks_of(&self.bookings[*at], booking))
            .collect();
        match speaking.as_slice() {
            [one] => Some(*one),
            _ => None,
        }
    }

    /// Several moves of one amount on one day, as when one money is split into equal parts, pair
    /// in the order they were booked: the first of those found, when all stand on one account and
    /// as many go out of this account as come into the other.
    fn first_of_equal_parts(&self, booking: &Candidate, found: &[usize]) -> Option<usize> {
        let [first, ..] = found else {
            return None;
        };
        let account = self.bookings[*first].account;
        let one_account = found.iter().all(|at| self.bookings[*at].account == account);
        let mine = self
            .free_on_the_day(booking.amount, &booking.day)
            .filter(|other| other.account == booking.account)
            .count();
        (one_account && mine == found.len()).then_some(*first)
    }

    /// Records the move of the booking at `at`, with its other half or as a half alone. The other
    /// half may be one made a line before.
    fn pair(
        &mut self,
        conn: &Connection,
        at: usize,
        other: Option<i64>,
        mut reason: Reason,
    ) -> rusqlite::Result<()> {
        let booking = &self.bookings[at];
        reason.inputs["day"] = json!(booking.day);
        reason.inputs["cents"] = json!(booking.amount.abs());
        let id = booking.id;
        let (out, into) = match other {
            Some(other) if booking.amount < 0 => (id, Some(other)),
            Some(other) => (other, Some(id)),
            None => (id, None),
        };
        Pair {
            out,
            into,
            rule: reason.rule,
            inputs: reason.inputs,
        }
        .store(conn, self.now)?;
        self.free.remove(&id);
        if let Some(other) = other {
            self.free.remove(&other);
        }
        self.made += 1;
        Ok(())
    }
}

fn candidates(conn: &Connection) -> rusqlite::Result<Vec<Candidate>> {
    conn.prepare(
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
            names_accounts: Vec::new(),
            said_by_the_owner: row.get(9)?,
        })
    })?
    .collect()
}

/// Makes the other half of a move on an own account that has no statement for its day. `None`
/// where a statement of that account covers the day: its own booking is the other half.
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
        return Ok(None);
    }
    let half = Mirrored {
        day: &booking.day,
        cents: booking.amount,
        kind: &booking.kind,
        other_side: booking.other_side.as_deref(),
        purpose: &booking.purpose,
    };
    Ok(Some(half.store_on(conn, account, rule)?))
}
