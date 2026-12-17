//! Income and spending from the bookings, the only source of money. A booking counts once: one
//! replaced by its CSV twin does not, a move between own accounts does not. A booking counts by
//! its direction, except that money in with a category of spending is a refund and lowers that
//! category, and money out with a category of income lowers that income, in the year the money
//! moved (knowledge/decision-evaluations.md). Every figure is of a period of whole months
//! (`Period`), a year being its twelve months.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};

use crate::money::Cents;

pub mod ends;
pub mod period;
pub mod steps;
pub mod wofuer;

pub use period::Period;

/// The bookings as they count, in place of the table `bookings`. A transfer of the owner to a person who paid an
/// invoice counts by what it paid for: each part it gives an invoice (a link with the rule `reimbursement`) is a row
/// of its own with the party of the invoice and no category of its own, so it counts in that party's category, and
/// the booking itself keeps only what no invoice took. A booking given away whole leaves no row of its own. An
/// invoice the owner says an account without statements paid is a row as well, although no booking carries it: its
/// gross as money out on the day of the invoice, with the party of the invoice, no account and a negative id, so no
/// move and no balance takes it for a booking.
pub(crate) const PIECES: &str = "(
    SELECT b.id, b.account_id, b.statement_id, b.day, b.replaced_by, b.party_id, b.category_id, b.no_category,
           b.amount_cents - coalesce((SELECT sum(l.cents) FROM links l WHERE l.booking_id = b.id AND l.rule = 'reimbursement' AND l.undone_at IS NULL), 0) AS amount_cents,
           NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.rule = 'reimbursement' AND l.undone_at IS NULL) AS whole
    FROM bookings b
    UNION ALL
    SELECT b.id, b.account_id, b.statement_id, b.day, b.replaced_by, d.party_id, NULL, 0, l.cents, 0
    FROM links l JOIN bookings b ON b.id = l.booking_id JOIN documents d ON d.id = l.document_id
    WHERE l.rule = 'reimbursement' AND l.undone_at IS NULL
    UNION ALL
    SELECT -o.id, NULL, NULL, o.day, NULL, d.party_id, NULL, 0, -o.cents, 1
    FROM paid_outside o JOIN documents d ON d.id = o.document_id
    WHERE o.undone_at IS NULL)";

/// The category a piece `b` of the party `p` counts in: its own, else its party's.
pub(crate) const CATEGORY: &str =
    "iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))";

/// The pieces `b` that count between the days `?1` and `?2`: none replaced by its twin, none given away whole, no
/// half of a move between own accounts.
pub(crate) const THAT_COUNT: &str = "b.replaced_by IS NULL AND (b.whole OR b.amount_cents <> 0)
      AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
      AND b.day >= ?1 AND b.day <= ?2";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Income,
    Spending,
}

/// The side a booking counts on and the amount it adds there, negative for a refund. `direction` is that of its
/// category as the archive stores it, "in" or "out".
pub fn side_of(cents: i64, direction: Option<&str>) -> (Side, i64) {
    match (cents >= 0, direction) {
        // Money in with a category of spending: a refund, it lowers the spending.
        (true, Some("out")) => (Side::Spending, -cents),
        // Money out with a category of income: it lowers the income.
        (false, Some("in")) => (Side::Income, cents),
        (true, _) => (Side::Income, cents),
        (false, _) => (Side::Spending, -cents),
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sum {
    pub cents: i64,
    /// How many bookings it is summed from.
    pub count: u32,
}

impl Sum {
    fn add(&mut self, cents: i64) {
        self.cents += cents;
        self.count += 1;
    }
}

/// A category or a party with its sum on one side. `None` is "Ohne Kategorie" or "Ohne Partei".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub side: Side,
    pub sum: Sum,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals {
    /// Income and spending hold one sum per month of the period, index 0 is its first month.
    pub income: Vec<Sum>,
    pub spending: Vec<Sum>,
    pub categories: Vec<Part>,
    pub parties: Vec<Part>,
}

/// The totals of the twelve months of a year, index 0 is January.
pub type Year = Totals;

impl Totals {
    pub fn total(&self, side: Side) -> Sum {
        let months = match side {
            Side::Income => &self.income,
            Side::Spending => &self.spending,
        };
        months.iter().fold(Sum::default(), |total, month| Sum {
            cents: total.cents + month.cents,
            count: total.count + month.count,
        })
    }
}

/// A year the calendar does not hold brought nothing.
pub fn year(conn: &Connection, year: i32) -> rusqlite::Result<Year> {
    match Period::year(year) {
        Some(whole) => period(conn, whole),
        None => Ok(Totals {
            income: vec![Sum::default(); 12],
            spending: vec![Sum::default(); 12],
            categories: Vec::new(),
            parties: Vec::new(),
        }),
    }
}

pub fn period(conn: &Connection, period: Period) -> rusqlite::Result<Totals> {
    let mut income = vec![Sum::default(); period.months()];
    let mut spending = vec![Sum::default(); period.months()];
    let mut categories: BTreeMap<Key, Sum> = BTreeMap::new();
    let mut parties: BTreeMap<Key, Sum> = BTreeMap::new();
    let mut statement = conn.prepare(&counted())?;
    let rows = statement.query_map(
        params![period.first.to_string(), period.last.to_string()],
        |row| {
            Ok((
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
                row.get::<_, Option<i64>>(3)?,
                row.get::<_, Option<String>>(4)?,
                row.get::<_, Option<String>>(5)?,
                row.get::<_, Option<i64>>(6)?,
                row.get::<_, Option<String>>(7)?,
            ))
        },
    )?;
    for row in rows {
        let (day, cents, category, direction, category_name, party, party_name) = row?;
        // A booking whose stored day is none lies in no month.
        let Some(index) = day
            .parse::<jiff::civil::Date>()
            .ok()
            .and_then(|day| period.month_of(day))
        else {
            continue;
        };
        let (side, amount) = side_of(cents, direction.as_deref());
        let months = match side {
            Side::Income => &mut income,
            Side::Spending => &mut spending,
        };
        if let Some(month) = months.get_mut(index) {
            month.add(amount);
        }
        categories
            .entry(Key::on(side, category, category_name))
            .or_default()
            .add(amount);
        parties
            .entry(Key::on(side, party, party_name))
            .or_default()
            .add(amount);
    }
    Ok(Totals {
        income,
        spending,
        categories: sorted(categories),
        parties: sorted(parties),
    })
}

/// The years that have something that counts, newest first: a booking, or an invoice paid from an account without
/// statements.
pub fn years(conn: &Connection) -> rusqlite::Result<Vec<i32>> {
    conn.prepare(&format!(
        "SELECT DISTINCT CAST(substr(b.day, 1, 4) AS INTEGER) FROM {PIECES} b WHERE b.replaced_by IS NULL ORDER BY 1 DESC"
    ))?
    .query_map([], |row| row.get(0))?
    .collect()
}

/// The first and the last day of a booking that counts, as ISO days, none for an archive without any.
pub fn days_held(conn: &Connection) -> rusqlite::Result<Option<(String, String)>> {
    conn.query_row(
        &format!("SELECT min(b.day), max(b.day) FROM {PIECES} b WHERE b.replaced_by IS NULL"),
        [],
        |row| {
            let first: Option<String> = row.get(0)?;
            let last: Option<String> = row.get(1)?;
            Ok(first.zip(last))
        },
    )
}

pub fn text(cents: i64) -> String {
    Cents::new(cents).to_string()
}

fn counted() -> String {
    format!(
        "SELECT b.id, b.day, b.amount_cents, {CATEGORY} AS category, c.direction, c.name, p.id, p.name
    FROM {PIECES} b
    LEFT JOIN parties p ON p.id = b.party_id
    LEFT JOIN categories c ON c.id = {CATEGORY}
    WHERE {THAT_COUNT}"
    )
}

/// A category or a party on one side. The fields stand in the order the parts of equal sums keep.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    id: Option<i64>,
    name: Option<String>,
    on_income: bool,
}

impl Key {
    fn on(side: Side, id: Option<i64>, name: Option<String>) -> Self {
        Self {
            id,
            name,
            on_income: side == Side::Income,
        }
    }
}

/// The larger first, the one without an id last.
fn sorted(sums: BTreeMap<Key, Sum>) -> Vec<Part> {
    let mut parts: Vec<Part> = sums
        .into_iter()
        .map(|(key, sum)| Part {
            id: key.id,
            name: key.name,
            side: if key.on_income {
                Side::Income
            } else {
                Side::Spending
            },
            sum,
        })
        .collect();
    parts.sort_by(|a, b| {
        a.id.is_none()
            .cmp(&b.id.is_none())
            .then(b.sum.cents.cmp(&a.sum.cents))
            .then(a.name.cmp(&b.name))
    });
    parts
}

#[cfg(test)]
mod tests;
