//! Recurring payments: subscriptions, contracts, insurances, rent and salary, found from the
//! bookings that count by their party, their rhythm and a near amount, at least three times. Each
//! comes with its last and next day, its amount in the year, a changed amount and whether it
//! ended. The owner can say one is none, and that stays (knowledge/decision-recurring.md).

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use jiff::civil::Date;
use jiff::{Span, Timestamp};
use rusqlite::{Connection, params};

use crate::money::Cents;

pub mod months;
pub mod moves;
pub mod row;

/// The bookings of a party that count: not replaced by a CSV twin, no move between own accounts.
const BOOKINGS: &str = "
    SELECT b.party_id, p.name, b.day, b.amount_cents, b.id
    FROM bookings b
    JOIN parties p ON p.id = b.party_id
    WHERE b.replaced_by IS NULL
      AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
    ORDER BY b.party_id, b.day, b.id";

/// The days between two payments that keep a rhythm, a few days late or early.
const MONTHLY_DAYS: RangeInclusive<i32> = 25..=36;
const QUARTERLY_DAYS: RangeInclusive<i32> = 80..=100;
const YEARLY_DAYS: RangeInclusive<i32> = 350..=380;

/// The days of two rhythms, where one payment was missed.
const MONTHLY_DAYS_ONE_MISSED: RangeInclusive<i32> = 52..=67;
const QUARTERLY_DAYS_ONE_MISSED: RangeInclusive<i32> = 170..=195;
const YEARLY_DAYS_ONE_MISSED: RangeInclusive<i32> = 715..=745;

const MONTHS_OF_A_YEAR: i64 = 12;
const MIN_PAYMENTS_OF_A_CHAIN: usize = 3;
/// A payment that did not come for this many rhythms has ended.
const RHYTHMS_UNTIL_ENDED: i64 = 2;

/// Two amounts are one payment when they differ by a fifth at most, or by a euro.
const NEAR_ONE_IN: i64 = 5;
const NEAR_MIN_CENTS: i64 = 100;

/// The payments a window is measured over: a year of a monthly run.
const WINDOW_PAYMENTS: usize = 12;
/// The amounts the span of the next amount is taken from: half a year of a monthly run.
const SPAN_AMOUNTS: usize = 6;
/// Up to this many days between the earliest and the latest a payment still has its day: a
/// weekend or a holiday moves a debit, the day of a subscription is known all the same.
const EXACT_DAYS: i64 = 4;

pub const MONTHS: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

pub fn month_name(day: Date) -> &'static str {
    MONTHS[usize::from(day.month().unsigned_abs()) - 1]
}

/// Sent to the window as the code `recurring_none` stores: `serde` writes each case in lower case, which is the code.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    serde::Serialize,
    serde::Deserialize,
    specta::Type,
)]
#[serde(rename_all = "lowercase")]
pub enum Rhythm {
    Monthly,
    Quarterly,
    Yearly,
}

impl Rhythm {
    pub const ALL: [Rhythm; 3] = [Rhythm::Monthly, Rhythm::Quarterly, Rhythm::Yearly];

    pub fn months(self) -> i64 {
        match self {
            Rhythm::Monthly => 1,
            Rhythm::Quarterly => 3,
            Rhythm::Yearly => 12,
        }
    }

    pub fn payments_of_a_year(self) -> i64 {
        MONTHS_OF_A_YEAR / self.months()
    }

    /// The word the window shows.
    pub fn name(self) -> &'static str {
        match self {
            Rhythm::Monthly => "monatlich",
            Rhythm::Quarterly => "vierteljährlich",
            Rhythm::Yearly => "jährlich",
        }
    }

    /// What `recurring_none` stores, apart from the word the window shows, so a changed word keeps what the owner
    /// said.
    fn code(self) -> &'static str {
        match self {
            Rhythm::Monthly => "monthly",
            Rhythm::Quarterly => "quarterly",
            Rhythm::Yearly => "yearly",
        }
    }

    fn of_code(code: &str) -> Option<Rhythm> {
        Rhythm::ALL.into_iter().find(|rhythm| rhythm.code() == code)
    }

    fn fits(self, days: i32) -> bool {
        match self {
            Rhythm::Monthly => MONTHLY_DAYS.contains(&days),
            Rhythm::Quarterly => QUARTERLY_DAYS.contains(&days),
            Rhythm::Yearly => YEARLY_DAYS.contains(&days),
        }
    }

    fn fits_one_missed(self, days: i32) -> bool {
        match self {
            Rhythm::Monthly => MONTHLY_DAYS_ONE_MISSED.contains(&days),
            Rhythm::Quarterly => QUARTERLY_DAYS_ONE_MISSED.contains(&days),
            Rhythm::Yearly => YEARLY_DAYS_ONE_MISSED.contains(&days),
        }
    }

    fn after(self, day: Date, times: i64) -> Date {
        // A day past the end of the calendar stays the day.
        day.checked_add(Span::new().months(self.months() * times))
            .unwrap_or(day)
    }
}

/// A changed amount: since which payment, and by how much more (negative: less) is paid or got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    pub day: Date,
    pub more_cents: i64,
}

impl Change {
    /// The amount rose, or stayed while its day moved: "mehr".
    pub fn rose(self) -> bool {
        self.more_cents >= 0
    }
}

/// What the running payments out cost, as positive cents: a month is a twelfth of the year, rounded half up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sums {
    pub month: i64,
    pub year: i64,
    pub running: u32,
}

/// The sums of the payments out that did not end, which "Wiederkehrend" and Konten show.
pub fn sums(found: &[Recurring]) -> Sums {
    sums_of(found, |payment| !payment.incoming)
}

/// The sums of the payments in that did not end, as positive cents and rounded as `sums` rounds.
pub fn incoming_sums(found: &[Recurring]) -> Sums {
    sums_of(found, |payment| payment.incoming)
}

fn sums_of(found: &[Recurring], of_side: impl Fn(&Recurring) -> bool) -> Sums {
    let running: Vec<&Recurring> = found
        .iter()
        .filter(|payment| !payment.ended && of_side(payment))
        .collect();
    let year: i64 = running.iter().map(|payment| payment.per_year.abs()).sum();
    Sums {
        month: (year + MONTHS_OF_YEAR / 2) / MONTHS_OF_YEAR,
        year,
        running: u32::try_from(running.len()).unwrap_or(u32::MAX),
    }
}

const MONTHS_OF_YEAR: i64 = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recurring {
    pub party: i64,
    pub name: String,
    pub incoming: bool,
    pub rhythm: Rhythm,
    /// The first payment of this run, which with party, direction and rhythm names it.
    pub since: Date,
    pub last: Date,
    /// `None` once it ended.
    pub next: Option<Date>,
    pub count: u32,
    /// The last amount, as booked (money out negative).
    pub cents: i64,
    pub per_year: i64,
    pub change: Option<Change>,
    /// Twice its rhythm without a payment.
    pub ended: bool,
    /// The bookings of the run, oldest first.
    pub bookings: Vec<i64>,
    /// How many days its payments came before and after the day the rhythm gave, at most: the
    /// window in which the next one is expected.
    pub early: i64,
    pub late: i64,
    /// The smallest and the largest of its last amounts, as booked.
    pub least: i64,
    pub most: i64,
}

impl Recurring {
    /// Whether the next payment has its day, as a subscription does, or only a window of days.
    pub fn exact(&self) -> bool {
        self.early + self.late <= EXACT_DAYS
    }

    /// Whether its last amounts differ, so the next one is only about the last.
    pub fn varies(&self) -> bool {
        self.least != self.most
    }

    /// The change as the window shows it: "seit März 2026 2,00 € mehr".
    pub fn change_text(&self) -> Option<String> {
        let change = self.change?;
        let word = if change.rose() { "mehr" } else { "weniger" };
        Some(format!(
            "seit {} {} {} {word}",
            month_name(change.day),
            change.day.year(),
            Cents::new(change.more_cents.abs())
        ))
    }
}

/// The recurring payments of the archive as of `today`: the running first, the larger first,
/// those that ended last. None the owner said is none.
pub fn found(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Recurring>> {
    let said_none = rejected(conn)?;
    let until = known_until(conn, today)?;
    let mut all = Vec::new();
    for (side, paid) in paid_by_party(conn)? {
        for chain in chains(&paid.payments) {
            let one = recurring_of(side, &paid, &chain, until);
            if !said_none.iter().any(|none| none.names(&one)) {
                all.push(one);
            }
        }
    }
    all.sort_by(|a, b| {
        a.ended
            .cmp(&b.ended)
            .then(b.per_year.abs().cmp(&a.per_year.abs()))
            .then(a.name.cmp(&b.name))
    });
    Ok(all)
}

/// The last day the archive knows: the end of the last statement read or the last booking, never
/// after today. A statement comes weeks after its month, so what ended is judged by this day.
pub fn known_until(conn: &Connection, today: Date) -> rusqlite::Result<Date> {
    let known: Option<String> = conn.query_row(
        "SELECT max(day) FROM (SELECT closing_day AS day FROM statements UNION ALL SELECT max(day) FROM bookings WHERE replaced_by IS NULL)",
        [],
        |row| row.get(0),
    )?;
    // A stored day that is none counts as no day known.
    Ok(known
        .and_then(|day| day.parse::<Date>().ok())
        .map_or(today, |day| day.min(today)))
}

/// What names a found payment from one finding to the next: its party, whether the money comes in, its rhythm and the
/// day of its first payment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecurringKey {
    pub party: i64,
    pub incoming: bool,
    pub rhythm: Rhythm,
    pub since: Date,
}

/// The owner says a found payment is none. It is not found again.
pub fn reject(conn: &Connection, payment: &RecurringKey, now: Timestamp) -> rusqlite::Result<()> {
    let RecurringKey {
        party,
        incoming,
        rhythm,
        since,
    } = *payment;
    conn.execute(
        "INSERT OR IGNORE INTO recurring_none (party_id, incoming, rhythm, since, decided_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![party, i64::from(incoming), rhythm.code(), since.to_string(), now.to_string()],
    )?;
    Ok(())
}

#[derive(Debug, Clone, Copy)]
struct Payment {
    day: Date,
    cents: i64,
}

/// What one party paid or got, oldest first. `ids` are the bookings of `payments`, in their order.
struct Paid {
    name: String,
    payments: Vec<Payment>,
    ids: Vec<i64>,
}

/// A party and whether the money came in.
type Side = (i64, bool);

fn paid_by_party(conn: &Connection) -> rusqlite::Result<BTreeMap<Side, Paid>> {
    let mut by_party: BTreeMap<Side, Paid> = BTreeMap::new();
    let mut statement = conn.prepare(BOOKINGS)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let (party, name, day, cents, id): (i64, String, String, i64, i64) = (
            row.get(0)?,
            row.get(1)?,
            row.get(2)?,
            row.get(3)?,
            row.get(4)?,
        );
        // A booking whose stored day is none belongs to no rhythm.
        let Ok(day) = day.parse::<Date>() else {
            continue;
        };
        let paid = by_party.entry((party, cents >= 0)).or_insert_with(|| Paid {
            name,
            payments: Vec::new(),
            ids: Vec::new(),
        });
        paid.payments.push(Payment { day, cents });
        paid.ids.push(id);
    }
    Ok(by_party)
}

/// A payment the owner said is none, as `recurring_none` names it.
struct Rejected {
    party: i64,
    incoming: bool,
    /// None for a code this version does not know, which names no payment.
    rhythm: Option<Rhythm>,
    since: String,
}

impl Rejected {
    fn names(&self, one: &Recurring) -> bool {
        self.party == one.party
            && self.incoming == one.incoming
            && self.rhythm == Some(one.rhythm)
            && self.since == one.since.to_string()
    }
}

fn rejected(conn: &Connection) -> rusqlite::Result<Vec<Rejected>> {
    conn.prepare("SELECT party_id, incoming, rhythm, since FROM recurring_none")?
        .query_map([], |row| {
            Ok(Rejected {
                party: row.get(0)?,
                incoming: row.get::<_, i64>(1)? != 0,
                rhythm: Rhythm::of_code(&row.get::<_, String>(2)?),
                since: row.get(3)?,
            })
        })?
        .collect()
}

fn recurring_of((party, incoming): Side, paid: &Paid, chain: &Chain, until: Date) -> Recurring {
    let run: Vec<Payment> = chain.links.iter().map(|at| paid.payments[*at]).collect();
    let rhythm = chain.rhythm;
    let (first, last) = (run[0], run[run.len() - 1]);
    let ended = until > rhythm.after(last.day, RHYTHMS_UNTIL_ENDED);
    let (early, late) = window_of(rhythm, &run);
    let last_amounts = run[run.len().saturating_sub(SPAN_AMOUNTS)..]
        .iter()
        .map(|payment| payment.cents);
    Recurring {
        party,
        name: paid.name.clone(),
        incoming,
        rhythm,
        since: first.day,
        last: last.day,
        next: (!ended).then(|| rhythm.after(last.day, 1)),
        // A count too large for its type is the largest.
        count: u32::try_from(run.len()).unwrap_or(u32::MAX),
        cents: last.cents,
        per_year: last.cents * rhythm.payments_of_a_year(),
        change: change_of(&run),
        ended,
        bookings: chain.links.iter().map(|at| paid.ids[*at]).collect(),
        early,
        late,
        least: last_amounts.clone().min().unwrap_or(last.cents),
        most: last_amounts.max().unwrap_or(last.cents),
    }
}

/// How early and how late the payments of a run came, each against the day the rhythm gave from
/// the payment before it, which is how the next day is reckoned.
fn window_of(rhythm: Rhythm, run: &[Payment]) -> (i64, i64) {
    let recent = &run[run.len().saturating_sub(WINDOW_PAYMENTS)..];
    recent.windows(2).fold((0, 0), |(early, late), pair| {
        let (before, after) = (pair[0].day, pair[1].day);
        let rhythms = if rhythm.fits_one_missed((after - before).get_days()) {
            2
        } else {
            1
        };
        let off = i64::from((after - rhythm.after(before, rhythms)).get_days());
        (early.max(-off), late.max(off))
    })
}

/// The change of the amount: the last amount differs from one that was paid at least twice before.
fn change_of(run: &[Payment]) -> Option<Change> {
    let last = run.last()?.cents;
    let start = run.iter().rposition(|payment| payment.cents != last)? + 1;
    let before = run[start - 1].cents;
    let paid_twice = start >= 2 && run[start - 2].cents == before;
    paid_twice.then(|| Change {
        day: run[start].day,
        more_cents: last.abs() - before.abs(),
    })
}

fn near(a: i64, b: i64) -> bool {
    (a - b).abs() <= (a.abs() / NEAR_ONE_IN).max(NEAR_MIN_CENTS)
}

/// Payments of one party and direction that follow each other in a rhythm, as places in its list.
struct Chain {
    rhythm: Rhythm,
    links: Vec<usize>,
}

/// The chains of one party and direction: from each payment the next one in the rhythm, a missed
/// one allowed, with an amount near the last or a new amount that comes again (a changed price).
/// Money in that is alone in its rhythm is the next one whatever its amount: a salary with a bonus
/// month is one salary. Monthly first, then quarterly, then yearly, each booking in one chain at
/// most. A chain needs three payments, and no more near amounts between its payments than half its
/// own, so the purchases at a shop are no recurring payment.
fn chains(payments: &[Payment]) -> Vec<Chain> {
    let mut chaining = Chaining {
        payments,
        taken: vec![false; payments.len()],
    };
    let mut found = Vec::new();
    for rhythm in Rhythm::ALL {
        for start in 0..payments.len() {
            if chaining.taken[start] {
                continue;
            }
            let links = chaining.from(rhythm, start);
            if links.len() < MIN_PAYMENTS_OF_A_CHAIN || chaining.is_shopping(&links) {
                continue;
            }
            for at in &links {
                chaining.taken[*at] = true;
            }
            found.push(Chain { rhythm, links });
        }
    }
    found
}

struct Chaining<'a> {
    payments: &'a [Payment],
    /// The payments a chain already holds.
    taken: Vec<bool>,
}

impl Chaining<'_> {
    fn from(&self, rhythm: Rhythm, start: usize) -> Vec<usize> {
        let mut links = vec![start];
        let mut last = start;
        while let Some(next) = self.next_after(rhythm, last) {
            links.push(next);
            last = next;
        }
        links
    }

    fn next_after(&self, rhythm: Rhythm, last: usize) -> Option<usize> {
        self.nearest(rhythm, last, Rhythm::fits)
            .or_else(|| self.nearest(rhythm, last, Rhythm::fits_one_missed))
    }

    /// The free payment after `last` whose days `in_rhythm` takes and whose amount is the nearest.
    fn nearest(
        &self,
        rhythm: Rhythm,
        last: usize,
        in_rhythm: fn(Rhythm, i32) -> bool,
    ) -> Option<usize> {
        let amount = self.payments[last].cents;
        let free: Vec<usize> = (last + 1..self.payments.len())
            .filter(|at| !self.taken[*at] && in_rhythm(rhythm, self.days_between(last, *at)))
            .collect();
        let alone = amount >= 0 && free.len() == 1;
        free.into_iter()
            .filter(|at| {
                alone || near(amount, self.payments[*at].cents) || self.comes_again(rhythm, *at)
            })
            .min_by_key(|at| (self.payments[*at].cents - amount).abs())
    }

    /// The same amount again in the rhythm: a new price, not a one-off.
    fn comes_again(&self, rhythm: Rhythm, at: usize) -> bool {
        (at + 1..self.payments.len()).any(|later| {
            !self.taken[later]
                && rhythm.fits(self.days_between(at, later))
                && self.payments[later].cents == self.payments[at].cents
        })
    }

    /// Whether more near amounts lie between the payments of a chain than half its own.
    fn is_shopping(&self, links: &[usize]) -> bool {
        let (first, end) = (links[0], links[links.len() - 1]);
        let typical = self.payments[end].cents;
        let others = (first..=end)
            .filter(|at| !links.contains(at) && near(typical, self.payments[*at].cents))
            .count();
        others * 2 > links.len()
    }

    fn days_between(&self, earlier: usize, later: usize) -> i32 {
        (self.payments[later].day - self.payments[earlier].day).get_days()
    }
}

#[cfg(test)]
mod tests;
