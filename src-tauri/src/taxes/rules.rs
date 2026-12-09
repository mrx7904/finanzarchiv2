//! Every document of a sender for the taxes, within a period: a rule by party assigns the filed invoices and receipts
//! of the party dated inside the period, with the switch its bookings without a document as well, and a later one
//! when it is filed. The owner's own assignment wins, a payment is assigned once, and an entry the owner took back
//! stays back (knowledge/decision-taxes.md, "By sender and period").

mod share;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};

use super::{Assignment, On, category_of, counted, day_of};

pub use share::Share;

const SHARES_IN_PERCENT: std::ops::RangeInclusive<i64> = 1..=100;

/// The days a rule holds by the date of a document, each end optional and both inside.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Period {
    pub from: Option<Date>,
    pub until: Option<Date>,
}

impl Period {
    pub fn holds(self, day: Date) -> bool {
        self.from.is_none_or(|from| from <= day) && self.until.is_none_or(|until| day <= until)
    }

    /// As the owner reads it: "ab 01.10.2023", "bis 30.09.2023", "01.10.2023 bis 30.09.2025" or "immer".
    pub fn text(self) -> String {
        match (self.from, self.until) {
            (None, None) => "immer".to_owned(),
            (Some(from), None) => format!("ab {}", crate::days::german(from)),
            (None, Some(until)) => format!("bis {}", crate::days::german(until)),
            (Some(from), Some(until)) => format!(
                "{} bis {}",
                crate::days::german(from),
                crate::days::german(until)
            ),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    pub party: i64,
    pub category: String,
    /// The share used for work or the household, 1 to 100.
    pub share_percent: i64,
    /// What is refunded of each document.
    pub refunded: Share,
    pub period: Period,
    /// Also the bookings to the party without a linked document.
    pub with_bookings: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredRule {
    pub id: i64,
    pub rule: Rule,
    pub party_name: String,
    /// The assignments the rule made that stand.
    pub entries: u32,
}

/// What a rule takes: the documents and bookings of the party inside the period with their sum, those it assigns with
/// what counts of them, and those left out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub found: u32,
    pub gross: i64,
    pub taken: u32,
    pub counted: i64,
    /// Assigned already, by the owner, by another rule or through their payment, or taken back by the owner.
    pub left_out: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum RuleError {
    #[error("Diese Steuerkategorie gibt es nicht.")]
    UnknownCategory,
    #[error("Der Anteil liegt zwischen 1 und 100 Prozent.")]
    Share,
    #[error("Erstattet ist ein Anteil, etwa 2/3 oder 50 %.")]
    Refunded,
    #[error("„Bis“ liegt vor „Von“.")]
    Period,
    #[error("Diesen Partner gibt es nicht mehr.")]
    NoParty,
    #[error("Diese Regel gibt es nicht mehr.")]
    Gone,
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

impl Rule {
    fn check(&self, conn: &Connection) -> Result<(), RuleError> {
        if category_of(&self.category).is_none() {
            return Err(RuleError::UnknownCategory);
        }
        if !SHARES_IN_PERCENT.contains(&self.share_percent) {
            return Err(RuleError::Share);
        }
        if !self.refunded.is_valid() {
            return Err(RuleError::Refunded);
        }
        if let (Some(from), Some(until)) = (self.period.from, self.period.until)
            && until < from
        {
            return Err(RuleError::Period);
        }
        let party: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM parties WHERE id = ?1)",
            [self.party],
            |row| row.get(0),
        )?;
        if party {
            Ok(())
        } else {
            Err(RuleError::NoParty)
        }
    }

    fn assignment(&self, gross: i64) -> Assignment {
        Assignment {
            category: self.category.clone(),
            share_percent: self.share_percent,
            refunded_cents: self.refunded.of(gross),
            labour_cents: None,
        }
    }
}

/// Every rule with its party, oldest first.
pub fn rules(conn: &Connection) -> rusqlite::Result<Vec<StoredRule>> {
    conn.prepare(
        "SELECT r.id, r.party_id, r.category, r.share_percent, r.refunded_parts, r.refunded_whole, r.from_day,
                r.until_day, r.with_bookings, p.name,
                (SELECT count(*) FROM tax_assignments t WHERE t.rule_id = r.id)
         FROM tax_rules r JOIN parties p ON p.id = r.party_id ORDER BY r.id",
    )?
    .query_map([], |row| {
        Ok(StoredRule {
            id: row.get(0)?,
            rule: Rule {
                party: row.get(1)?,
                category: row.get(2)?,
                share_percent: row.get(3)?,
                refunded: Share {
                    parts: row.get(4)?,
                    whole: row.get(5)?,
                },
                period: Period {
                    from: row.get::<_, Option<String>>(6)?.as_deref().and_then(day_of),
                    until: row.get::<_, Option<String>>(7)?.as_deref().and_then(day_of),
                },
                with_bookings: row.get(8)?,
            },
            party_name: row.get(9)?,
            entries: row.get(10)?,
        })
    })?
    .collect()
}

/// What the rule would take, the rule `own` changed to it where given. Nothing is kept.
pub fn preview(
    conn: &Connection,
    rule: &Rule,
    own: Option<i64>,
    now: Timestamp,
) -> Result<Tally, RuleError> {
    let tx = conn.unchecked_transaction()?;
    let tally = match own {
        Some(id) => change_in(&tx, id, rule, now)?,
        None => add_in(&tx, rule, now)?.1,
    };
    tx.rollback()?;
    Ok(tally)
}

/// Keeps a new rule and assigns what it takes, in one transaction. Returns its id and what it took.
pub fn add(conn: &Connection, rule: &Rule, now: Timestamp) -> Result<(i64, Tally), RuleError> {
    let tx = conn.unchecked_transaction()?;
    let added = add_in(&tx, rule, now)?;
    tx.commit()?;
    Ok(added)
}

fn add_in(conn: &Connection, rule: &Rule, now: Timestamp) -> Result<(i64, Tally), RuleError> {
    rule.check(conn)?;
    conn.execute(
        "INSERT INTO tax_rules (party_id, category, share_percent, refunded_parts, refunded_whole, from_day, until_day,
           with_bookings, made_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            rule.party,
            rule.category,
            rule.share_percent,
            rule.refunded.parts,
            rule.refunded.whole,
            rule.period.from.map(|day| day.to_string()),
            rule.period.until.map(|day| day.to_string()),
            rule.with_bookings,
            now.to_string()
        ],
    )?;
    let id = conn.last_insert_rowid();
    Ok((id, apply(conn, id, rule, now)?))
}

/// Changes a rule: the assignments it made are set anew, what the owner changed by hand since stays. One transaction.
pub fn change(conn: &Connection, id: i64, rule: &Rule, now: Timestamp) -> Result<Tally, RuleError> {
    let tx = conn.unchecked_transaction()?;
    let tally = change_in(&tx, id, rule, now)?;
    tx.commit()?;
    Ok(tally)
}

fn change_in(conn: &Connection, id: i64, rule: &Rule, now: Timestamp) -> Result<Tally, RuleError> {
    rule.check(conn)?;
    let changed = conn.execute(
        "UPDATE tax_rules SET party_id = ?2, category = ?3, share_percent = ?4, refunded_parts = ?5, refunded_whole = ?6,
           from_day = ?7, until_day = ?8, with_bookings = ?9 WHERE id = ?1",
        params![
            id,
            rule.party,
            rule.category,
            rule.share_percent,
            rule.refunded.parts,
            rule.refunded.whole,
            rule.period.from.map(|day| day.to_string()),
            rule.period.until.map(|day| day.to_string()),
            rule.with_bookings
        ],
    )?;
    if changed == 0 {
        return Err(RuleError::Gone);
    }
    conn.execute("DELETE FROM tax_assignments WHERE rule_id = ?1", [id])?;
    Ok(apply(conn, id, rule, now)?)
}

/// Ends a rule: the assignments it made go, each the owner changed by hand since stays. One transaction. Returns how
/// many went.
pub fn remove(conn: &Connection, id: i64) -> Result<usize, RuleError> {
    let tx = conn.unchecked_transaction()?;
    let gone = tx.execute("DELETE FROM tax_assignments WHERE rule_id = ?1", [id])?;
    tx.execute("DELETE FROM tax_rule_declined WHERE rule_id = ?1", [id])?;
    if tx.execute("DELETE FROM tax_rules WHERE id = ?1", [id])? == 0 {
        return Err(RuleError::Gone);
    }
    tx.commit()?;
    Ok(gone)
}

/// A document just filed is assigned by the rules of its party. No transaction of its own: it runs in the one of the
/// stage that filed it.
pub fn on_filed(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<()> {
    let party: Option<i64> = conn
        .query_row(
            "SELECT party_id FROM documents WHERE id = ?1",
            [document],
            |row| row.get(0),
        )
        .optional()?
        .flatten();
    let Some(party) = party else {
        return Ok(());
    };
    for stored in rules(conn)?
        .into_iter()
        .filter(|stored| stored.rule.party == party)
    {
        apply(conn, stored.id, &stored.rule, now)?;
    }
    Ok(())
}

/// Every rule once more, at each start: a document whose party or date came since is taken, one that left the party
/// or the period goes. Returns how many entries the rules hold.
pub fn apply_all(conn: &Connection, now: Timestamp) -> rusqlite::Result<u32> {
    let tx = conn.unchecked_transaction()?;
    let mut taken = 0;
    for stored in rules(&tx)? {
        taken += apply(&tx, stored.id, &stored.rule, now)?.taken;
    }
    tx.commit()?;
    Ok(taken)
}

/// The owner took an entry of a rule back: the rule never assigns it again. Runs before the entry goes.
pub(super) fn decline(conn: &Connection, on: On, now: Timestamp) -> rusqlite::Result<()> {
    let (column, id) = column_of(on);
    conn.execute(
        &format!(
            "INSERT OR IGNORE INTO tax_rule_declined (rule_id, {column}, declined_at)
             SELECT rule_id, {column}, ?2 FROM tax_assignments WHERE {column} = ?1 AND rule_id IS NOT NULL"
        ),
        params![id, now.to_string()],
    )?;
    Ok(())
}

/// What a rule is on: a document or a booking of its party inside its period, with what was paid, positive.
struct Candidate {
    on: On,
    gross: i64,
}

enum Taken {
    Counted(i64),
    LeftOut,
}

fn apply(conn: &Connection, id: i64, rule: &Rule, now: Timestamp) -> rusqlite::Result<Tally> {
    let candidates = candidates(conn, rule)?;
    drop_strays(conn, id, &candidates)?;
    let applying = Applying { id, rule, now };
    let mut tally = Tally::default();
    for candidate in &candidates {
        tally.found += 1;
        tally.gross += candidate.gross;
        match take(conn, &applying, candidate)? {
            Taken::Counted(cents) => {
                tally.taken += 1;
                tally.counted += cents;
            }
            Taken::LeftOut => tally.left_out += 1,
        }
    }
    Ok(tally)
}

/// The filed invoices and receipts of the party dated inside the period, oldest first, then with the switch its
/// bookings out without a linked document there. A receipt paired with its invoice is the invoice's payment and no
/// candidate of its own; a document without a date or an amount waits for them.
fn candidates(conn: &Connection, rule: &Rule) -> rusqlite::Result<Vec<Candidate>> {
    let documents: Vec<i64> = conn
        .prepare(
            "SELECT d.id FROM documents d WHERE d.party_id = ?1 AND d.kind IN ('invoice', 'receipt') AND d.state = 'filed'
               AND NOT EXISTS (SELECT 1 FROM receipts_of r WHERE r.receipt_id = d.id AND r.undone_at IS NULL)",
        )?
        .query_map([rule.party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut dated = Vec::new();
    for document in documents {
        let chosen = crate::checks::chosen_of(conn, document)?;
        let day = chosen
            .get("invoice_date")
            .and_then(|seen| day_of(&seen.value));
        let gross = chosen
            .get("gross")
            .and_then(|seen| seen.value.parse::<i64>().ok());
        if let (Some(day), Some(gross)) = (day, gross)
            && rule.period.holds(day)
        {
            dated.push((day, document, gross.abs()));
        }
    }
    dated.sort_unstable();
    let mut found: Vec<Candidate> = dated
        .into_iter()
        .map(|(_, document, gross)| Candidate {
            on: On::Document(document),
            gross,
        })
        .collect();
    if rule.with_bookings {
        found.extend(bookings_without_document(conn, rule)?);
    }
    Ok(found)
}

fn bookings_without_document(conn: &Connection, rule: &Rule) -> rusqlite::Result<Vec<Candidate>> {
    let rows: Vec<(i64, String, i64)> = conn
        .prepare(
            "SELECT b.id, b.day, b.amount_cents FROM bookings b
             WHERE b.party_id = ?1 AND b.replaced_by IS NULL AND b.amount_cents < 0
               AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
             ORDER BY b.day, b.id",
        )?
        .query_map([rule.party], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, day, _)| day_of(day).is_some_and(|day| rule.period.holds(day)))
        .map(|(booking, _, cents)| Candidate {
            on: On::Booking(booking),
            gross: cents.abs(),
        })
        .collect())
}

/// The entries of the rule whose document or booking it no longer takes go.
fn drop_strays(conn: &Connection, id: i64, candidates: &[Candidate]) -> rusqlite::Result<()> {
    let entries: Vec<(i64, Option<i64>, Option<i64>)> = conn
        .prepare("SELECT id, document_id, booking_id FROM tax_assignments WHERE rule_id = ?1")?
        .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    for (entry, document, booking) in entries {
        let on = match (document, booking) {
            (Some(document), _) => On::Document(document),
            (None, Some(booking)) => On::Booking(booking),
            (None, None) => continue,
        };
        if !candidates.iter().any(|candidate| candidate.on == on) {
            conn.execute("DELETE FROM tax_assignments WHERE id = ?1", [entry])?;
        }
    }
    Ok(())
}

/// A rule at work: which it is, what it gives and when.
struct Applying<'a> {
    id: i64,
    rule: &'a Rule,
    now: Timestamp,
}

fn take(conn: &Connection, applying: &Applying, candidate: &Candidate) -> rusqlite::Result<Taken> {
    let (column, target) = column_of(candidate.on);
    let declined: bool = conn.query_row(
        &format!(
            "SELECT EXISTS (SELECT 1 FROM tax_rule_declined WHERE rule_id = ?1 AND {column} = ?2)"
        ),
        params![applying.id, target],
        |row| row.get(0),
    )?;
    if declined {
        return Ok(Taken::LeftOut);
    }
    if let Some(assignment) = super::assignment_of(conn, candidate.on)? {
        let by: Option<i64> = conn.query_row(
            &format!("SELECT rule_id FROM tax_assignments WHERE {column} = ?1"),
            [target],
            |row| row.get(0),
        )?;
        return Ok(if by == Some(applying.id) {
            Taken::Counted(counted(candidate.gross, &assignment))
        } else {
            Taken::LeftOut
        });
    }
    if payment_assigned(conn, candidate.on)? {
        return Ok(Taken::LeftOut);
    }
    let assignment = applying.rule.assignment(candidate.gross);
    conn.execute(
        &format!(
            "INSERT INTO tax_assignments ({column}, category, share_percent, refunded_cents, labour_cents, made_at, rule_id)
             VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6)"
        ),
        params![
            target,
            assignment.category,
            assignment.share_percent,
            assignment.refunded_cents,
            applying.now.to_string(),
            applying.id
        ],
    )?;
    Ok(Taken::Counted(counted(candidate.gross, &assignment)))
}

fn column_of(on: On) -> (&'static str, i64) {
    match on {
        On::Document(document) => ("document_id", document),
        On::Booking(booking) => ("booking_id", booking),
    }
}

/// Whether the payment of a document is assigned already: on a booking that paid it, or on another document that
/// booking paid.
fn payment_assigned(conn: &Connection, on: On) -> rusqlite::Result<bool> {
    let On::Document(document) = on else {
        return Ok(false);
    };
    conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM links l WHERE l.document_id = ?1 AND l.undone_at IS NULL AND (
             EXISTS (SELECT 1 FROM tax_assignments t WHERE t.booking_id = l.booking_id)
             OR EXISTS (SELECT 1 FROM links o JOIN tax_assignments t ON t.document_id = o.document_id
                        WHERE o.booking_id = l.booking_id AND o.undone_at IS NULL AND o.document_id <> ?1)))",
        [document],
        |row| row.get(0),
    )
}

#[cfg(test)]
mod tests;
