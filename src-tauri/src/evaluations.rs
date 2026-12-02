//! Income and spending from the bookings (#33, FA-37), the only source of money. A booking counts
//! once: one replaced by its CSV twin does not, a move between own accounts does not. A booking
//! counts by its direction, except that money in with a category of spending is a refund and lowers
//! that category, and money out with a category of income lowers that income, in the year the
//! money moved (knowledge/decision-evaluations.md). Since #112 every figure is of a period of whole
//! months (`Period`), a year being its twelve months.

use std::collections::BTreeMap;

use rusqlite::{Connection, params};

use crate::money::Cents;

pub mod period;
pub mod steps;

pub use period::Period;

/// The bookings as they count (#166), in place of the table `bookings`. A transfer of the owner to a person who paid
/// an invoice counts by what it paid for: each part it gives an invoice (a link with the rule `reimbursement`) is a
/// row of its own with the party of the invoice and no category of its own, so it counts in that party's category,
/// and the booking itself keeps only what no invoice took. A booking given away whole leaves no row of its own.
/// An invoice the owner says an account without statements paid (#167) is a row as well, although no booking carries
/// it: its gross as money out on the day of the invoice, with the party of the invoice, no account and a negative id,
/// so no move and no balance takes it for a booking.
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

/// The bookings that count, with their effective category: their own, else their party's.
fn counted() -> String {
    format!(
        "SELECT b.id, b.day, b.amount_cents, iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) AS category, c.direction, c.name, p.id, p.name
    FROM {PIECES} b
    LEFT JOIN parties p ON p.id = b.party_id
    LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))
    WHERE b.replaced_by IS NULL AND (b.whole OR b.amount_cents <> 0)
      AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
      AND b.day >= ?1 AND b.day <= ?2"
    )
}

/// Whether a booking is income or spending, and by how much it moves that side.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Income,
    Spending,
}

/// The side a booking counts on and the amount it adds there (negative for a refund).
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

/// A sum with its count of bookings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Sum {
    pub cents: i64,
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

/// What a period brought, by month, category and party.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Totals {
    /// One per month of the period, index 0 is its first month.
    pub income: Vec<Sum>,
    pub spending: Vec<Sum>,
    pub categories: Vec<Part>,
    pub parties: Vec<Part>,
}

/// What a year brought: its twelve months, index 0 is January.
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

type Key = (Option<i64>, Option<String>, bool);

fn sorted(map: BTreeMap<Key, Sum>) -> Vec<Part> {
    let mut parts: Vec<Part> = map
        .into_iter()
        .map(|((id, name, income), sum)| Part {
            id,
            name,
            side: if income { Side::Income } else { Side::Spending },
            sum,
        })
        .collect();
    // The larger first, the one without a name last.
    parts.sort_by(|a, b| {
        a.id.is_none()
            .cmp(&b.id.is_none())
            .then(b.sum.cents.cmp(&a.sum.cents))
            .then(a.name.cmp(&b.name))
    });
    parts
}

/// What a year brought, by month, category and party: the period of its twelve months.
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

/// What a period brought, by month, category and party.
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
        let Some(index) = day
            .parse::<jiff::civil::Date>()
            .ok()
            .and_then(|day| period.month_of(day))
        else {
            continue;
        };
        let (side, amount) = side_of(cents, direction.as_deref());
        let income_side = side == Side::Income;
        let month = match side {
            Side::Income => income.get_mut(index),
            Side::Spending => spending.get_mut(index),
        };
        if let Some(month) = month {
            month.add(amount);
        }
        categories
            .entry((category, category_name, income_side))
            .or_default()
            .add(amount);
        parties
            .entry((party, party_name, income_side))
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

/// The years that have bookings, newest first.
pub fn years(conn: &Connection) -> rusqlite::Result<Vec<i32>> {
    conn.prepare("SELECT DISTINCT CAST(substr(day, 1, 4) AS INTEGER) FROM bookings WHERE replaced_by IS NULL ORDER BY 1 DESC")?
        .query_map([], |row| row.get(0))?
        .collect()
}

/// A sum as the window shows it.
pub fn text(cents: i64) -> String {
    Cents::new(cents).to_string()
}

#[cfg(test)]
mod tests;
