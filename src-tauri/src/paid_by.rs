//! An invoice another person paid for the owner. The owner says who paid it and which of the owner's transfers to
//! that person gave money back for it. The invoice then counts as paid by that person, and each transfer is a link
//! with the rule `reimbursement` and the cents it gives this invoice: the owner's share. Nothing here is decided by
//! a rule, the archive only asks (knowledge/decision-payments.md, "Paid by someone else").

use std::collections::HashMap;
use std::ops::RangeInclusive;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::invoices::date_of;
use crate::links::{Link, plus};

mod questions;

pub use questions::{Asked, questions};

pub const RULE: &str = "paid-by.owner:1";
/// The rule of a link from such an invoice to a transfer of the owner to the person who paid it.
pub const RULE_LINK: &str = "reimbursement";
/// The field under which the owner answers "Nein": nobody else paid it, and the archive asks no more.
pub const NOT_OTHER: &str = "paid_by_none";

pub mod parameters {
    /// Days before the date of the invoice a transfer to the person may lie: money given in advance.
    pub const DAYS_BEFORE: i64 = 30;
    /// Days after the due day a transfer may lie: a trip paid back in parts over months.
    pub const DAYS_AFTER_DUE: i64 = 120;
    /// An invoice overdue for this many days is asked about.
    pub const ASK_AFTER_DAYS: i64 = 30;
    /// Transfers that make a share of the gross within this many cents are ticked first.
    pub const NEAR_CENTS: i64 = 100;
    /// A share is the gross split among up to this many: the whole, a half, a third or a quarter.
    pub const MAX_SHARERS: i64 = 4;
}

const WORDS_OF_A_PERSONS_NAME: RangeInclusive<usize> = 2..=4;
const MIN_LETTERS_OF_A_NAME_WORD: usize = 2;

/// A private person the owner transferred money to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payer {
    pub party: i64,
    pub name: String,
    /// Whether its category, if any, is the owner's: a shop gets one from a rule or the model, a person none.
    pub plain: bool,
}

/// The parties the owner transferred money to that are a private person: no firm (a legal form, a name that is no
/// person's, a payment service, a sender of documents) and no own account (an IBAN or a name of the owner).
pub fn persons(conn: &Connection) -> rusqlite::Result<Vec<Payer>> {
    let own_names: Vec<String> = crate::readers::own_names(conn)?
        .into_iter()
        .map(|name| name.to_lowercase())
        .collect();
    let paid: Vec<(Payer, Option<String>)> = conn
        .prepare(
            "SELECT p.id, p.name, p.category_id IS NULL OR coalesce(p.category_by, '') = 'owner',
                    (SELECT group_concat(s.spelling, char(10)) FROM party_aliases s WHERE s.party_id = p.id)
             FROM parties p
             WHERE EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id AND b.amount_cents < 0 AND b.replaced_by IS NULL
                   AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))
               AND NOT EXISTS (SELECT 1 FROM documents d WHERE d.party_id = p.id)
               AND NOT EXISTS (SELECT 1 FROM party_aliases s JOIN accounts a ON replace(a.iban, ' ', '') = replace(s.iban, ' ', '') WHERE s.party_id = p.id)
             ORDER BY p.name COLLATE NOCASE, p.id",
        )?
        .query_map([], |row| {
            let payer = Payer {
                party: row.get(0)?,
                name: row.get(1)?,
                plain: row.get(2)?,
            };
            Ok((payer, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(paid
        .into_iter()
        .filter(|(payer, spellings)| {
            // The name of a party has lost its legal form, so the spellings the bank and the documents printed
            // are asked as well.
            person_name(&payer.name)
                && spellings
                    .as_deref()
                    .unwrap_or_default()
                    .lines()
                    .all(|spelling| {
                        !crate::readers::name::has_legal_form(spelling)
                            && !crate::categorize::payment_service(spelling)
                    })
        })
        .filter(|(payer, _)| {
            let folded = payer
                .name
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            !own_names.contains(&folded)
        })
        .map(|(payer, _)| payer)
        .collect())
}

/// A transfer of the owner to a person, as the dialog lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Transfer {
    pub booking: i64,
    /// ISO day.
    pub day: String,
    /// What was transferred, a positive amount.
    pub cents: i64,
    /// What of it no invoice took yet.
    pub free: i64,
    pub purpose: String,
    /// Whether the archive ticks it first.
    pub ticked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub party: i64,
    pub name: String,
    pub transfers: Vec<Transfer>,
}

/// What the dialog "Von jemand anderem bezahlt …" shows for an invoice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub document: i64,
    pub gross: i64,
    /// The persons with transfers in the window first, then the others, each by name.
    pub persons: Vec<Person>,
    /// The one person with transfers in the window, when there is exactly one.
    pub suggested: Option<i64>,
}

/// None when the document is no filed invoice with a gross.
pub fn offer(conn: &Connection, document: i64) -> rusqlite::Result<Option<Offer>> {
    let Some(invoice) = invoice_of(conn, document)? else {
        return Ok(None);
    };
    let mut found = Vec::new();
    for payer in persons(conn)? {
        found.push(Person {
            transfers: transfers(conn, payer.party, &invoice)?,
            party: payer.party,
            name: payer.name,
        });
    }
    // Stable: the persons come by name, those with transfers move to the front.
    found.sort_by_key(|person| person.transfers.is_empty());
    let mut with_transfers = found.iter().filter(|person| !person.transfers.is_empty());
    let suggested = match (with_transfers.next(), with_transfers.next()) {
        (Some(one), None) => Some(one.party),
        _ => None,
    };
    Ok(Some(Offer {
        document,
        gross: invoice.gross,
        persons: found,
        suggested,
    }))
}

/// German, for the owner.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("Diese Rechnung ist schon bezahlt oder keine abgelegte Rechnung mit Betrag.")]
    Invoice,
    #[error("Diese Partei ist keine Privatperson, an die du überwiesen hast.")]
    Person,
    #[error("Eine der Überweisungen passt nicht mehr zu dieser Rechnung.")]
    Transfer,
}

#[derive(Debug, thiserror::Error)]
pub enum MarkError {
    #[error(transparent)]
    Refused(#[from] Refused),
    #[error(transparent)]
    Database(#[from] rusqlite::Error),
}

/// Who paid an invoice for the owner, and the transfers the owner ticked as money given back for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhoPaid<'a> {
    pub party: i64,
    pub transfers_back: &'a [i64],
}

/// A seam of the tests: who paid, by its two parts.
#[cfg(test)]
pub fn by(party: i64, transfers_back: &[i64]) -> WhoPaid<'_> {
    WhoPaid {
        party,
        transfers_back,
    }
}

/// The owner's decision: `party` paid the invoice, and the ticked transfers gave money back for it. Each transfer
/// gives what it still has, the oldest first, until the gross is reached, so the parts never exceed a transfer nor
/// the gross. None ticked: the owner paid nothing back. Returns the owner's share in cents.
pub fn mark(
    conn: &Connection,
    document: i64,
    who: WhoPaid<'_>,
    now: Timestamp,
) -> Result<i64, MarkError> {
    let WhoPaid {
        party,
        transfers_back: bookings,
    } = who;
    let tx = conn.unchecked_transaction()?;
    let Some(invoice) = invoice_of(&tx, document)? else {
        return Err(Refused::Invoice.into());
    };
    if !unpaid(&tx, document)? {
        return Err(Refused::Invoice.into());
    }
    let Some(payer) = persons(&tx)?.into_iter().find(|payer| payer.party == party) else {
        return Err(Refused::Person.into());
    };
    let offered = transfers(&tx, party, &invoice)?;
    if bookings
        .iter()
        .any(|booking| !offered.iter().any(|transfer| transfer.booking == *booking))
    {
        return Err(Refused::Transfer.into());
    }
    let ticked = offered
        .iter()
        .filter(|transfer| bookings.contains(&transfer.booking));
    let decision = Decision {
        document,
        payer: &payer,
        gross: invoice.gross,
        parts: parts_of(ticked, invoice.gross),
    };
    decision.store(&tx, now)?;
    tx.commit()?;
    Ok(decision.share())
}

/// What one transfer gives an invoice.
struct Part {
    booking: i64,
    cents: i64,
}

fn parts_of<'a>(ticked: impl Iterator<Item = &'a Transfer>, gross: i64) -> Vec<Part> {
    let mut left = gross;
    let mut parts = Vec::new();
    for transfer in ticked {
        let cents = transfer.free.min(left);
        if cents <= 0 {
            continue;
        }
        left -= cents;
        parts.push(Part {
            booking: transfer.booking,
            cents,
        });
    }
    parts
}

struct Decision<'a> {
    document: i64,
    payer: &'a Payer,
    gross: i64,
    parts: Vec<Part>,
}

impl Decision<'_> {
    fn share(&self) -> i64 {
        self.parts.iter().map(|part| part.cents).sum()
    }

    fn store(&self, conn: &Connection, now: Timestamp) -> rusqlite::Result<()> {
        let party = self.payer.party;
        conn.execute(
            "INSERT INTO paid_by (document_id, party_id, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                self.document,
                party,
                RULE,
                json!({ "party": party, "name": self.payer.name, "gross": self.gross, "share": self.share(), "bookings": self.parts.iter().map(|part| part.booking).collect::<Vec<_>>() }).to_string(),
                now.to_string()
            ],
        )?;
        for part in &self.parts {
            Link {
                document: self.document,
                booking: part.booking,
                // Money out, as every link of an invoice.
                cents: -part.cents,
                rule: RULE_LINK,
                inputs: json!({ "party": party, "part": part.cents, "gross": self.gross }),
            }
            .store(conn, now)?;
        }
        crate::links::forget_question(conn, self.document)
    }
}

/// "Rückgängig": the transfers are free again and the invoice is open as before. The undone decision stays, so the
/// archive does not ask about this invoice again. Returns whether there was one.
pub fn undo(conn: &Connection, document: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let tx = conn.unchecked_transaction()?;
    let changed = tx.execute(
        "UPDATE paid_by SET undone_at = ?2 WHERE document_id = ?1 AND undone_at IS NULL",
        params![document, now.to_string()],
    )?;
    if changed > 0 {
        tx.execute(
            "UPDATE links SET undone_at = ?2 WHERE document_id = ?1 AND rule = ?3 AND undone_at IS NULL",
            params![document, now.to_string(), RULE_LINK],
        )?;
    }
    tx.commit()?;
    Ok(changed > 0)
}

/// Who paid an invoice, as `invoices::payments` and the window take it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paid {
    pub party: i64,
    pub name: String,
    /// The day of the last transfer, else the owner's day of the decision.
    pub day: Option<Date>,
    /// The sum of the parts of the owner's transfers.
    pub share: i64,
    /// As stored.
    pub decided_at: String,
}

/// By document.
pub fn payers(conn: &Connection) -> rusqlite::Result<HashMap<i64, Paid>> {
    conn.prepare(
        "SELECT pb.document_id, pb.party_id, p.name, pb.decided_at,
                    (SELECT max(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id
                      WHERE l.document_id = pb.document_id AND l.rule = ?1 AND l.undone_at IS NULL),
                    (SELECT coalesce(-sum(l.cents), 0) FROM links l
                      WHERE l.document_id = pb.document_id AND l.rule = ?1 AND l.undone_at IS NULL)
             FROM paid_by pb JOIN parties p ON p.id = pb.party_id WHERE pb.undone_at IS NULL",
    )?
    .query_map([RULE_LINK], |row| {
        let decided_at: String = row.get(3)?;
        let last_transfer: Option<String> = row.get(4)?;
        let paid = Paid {
            party: row.get(1)?,
            name: row.get(2)?,
            day: last_transfer
                .as_deref()
                .and_then(date_of)
                .or_else(|| owners_day_of(&decided_at)),
            share: row.get(5)?,
            decided_at,
        };
        Ok((row.get(0)?, paid))
    })?
    .collect()
}

/// The owner's local day of a stored moment, or the day a stored day names.
fn owners_day_of(moment: &str) -> Option<Date> {
    crate::days::local_day(moment).or_else(|| date_of(moment))
}

#[derive(Debug, Clone)]
struct Invoice {
    gross: i64,
    issued: Date,
    due: Date,
    from: Date,
    until: Date,
    /// The words of its sender, its item and its name, which a transfer for it may name.
    words: Vec<String>,
}

/// A filed invoice with a gross, its days as `invoices::payments` takes them, and the window of its transfers.
fn invoice_of(conn: &Connection, document: i64) -> rusqlite::Result<Option<Invoice>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT coalesce(name, original_name), imported_at FROM documents WHERE id = ?1 AND kind = 'invoice' AND state = 'filed'",
            [document],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((name, imported_at)) = row else {
        return Ok(None);
    };
    let chosen = crate::checks::chosen_of(conn, document)?;
    let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
    let Some(gross) = get("gross")
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|gross| *gross > 0)
    else {
        return Ok(None);
    };
    let Some(issued) = get("invoice_date")
        .and_then(|value| date_of(&value))
        .or_else(|| date_of(&imported_at))
    else {
        return Ok(None);
    };
    let due = get("due_date")
        .and_then(|value| date_of(&value))
        .unwrap_or_else(|| plus(issued, crate::invoices::DUE_AFTER_DAYS));
    let mut words = words_of(&name);
    for field in ["sender", "item"] {
        if let Some(value) = get(field) {
            words.extend(words_of(&crate::naming::without_legal_form(&value)));
        }
    }
    words.sort();
    words.dedup();
    Ok(Some(Invoice {
        gross,
        issued,
        due,
        from: plus(issued, -parameters::DAYS_BEFORE),
        until: plus(due.max(issued), parameters::DAYS_AFTER_DUE),
        words,
    }))
}

/// Whether an invoice can be marked: nothing paid it yet, neither a booking, a receipt, another person nor an
/// account without statements.
fn unpaid(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM links WHERE document_id = ?1 AND undone_at IS NULL)
            AND NOT EXISTS (SELECT 1 FROM receipts_of WHERE invoice_id = ?1 AND undone_at IS NULL)
            AND NOT EXISTS (SELECT 1 FROM paid_by WHERE document_id = ?1 AND undone_at IS NULL)
            AND NOT EXISTS (SELECT 1 FROM paid_outside WHERE document_id = ?1 AND undone_at IS NULL)",
        [document],
        |row| row.get(0),
    )
}

/// The owner's transfers to a person in the window of an invoice that still have money to give, oldest first, each
/// ticked where it looks like money for this invoice. A transfer a rule linked to a document of its own is taken, a
/// part given to another invoice is not free.
fn transfers(conn: &Connection, party: i64, invoice: &Invoice) -> rusqlite::Result<Vec<Transfer>> {
    let mut found: Vec<Transfer> = conn
        .prepare(
            "SELECT b.id, b.day, -b.amount_cents, b.purpose,
                    coalesce((SELECT sum(l.cents) FROM links l WHERE l.booking_id = b.id AND l.rule = ?4 AND l.undone_at IS NULL), 0)
             FROM bookings b
             WHERE b.party_id = ?1 AND b.amount_cents < 0 AND b.replaced_by IS NULL AND b.day >= ?2 AND b.day <= ?3
               AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
               AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.rule <> ?4 AND l.undone_at IS NULL)
             ORDER BY b.day, b.id",
        )?
        .query_map(
            params![party, invoice.from.to_string(), invoice.until.to_string(), RULE_LINK],
            |row| {
                let cents: i64 = row.get(2)?;
                // The parts of a link are money out, so they are below zero.
                let given: i64 = row.get(4)?;
                Ok(Transfer {
                    booking: row.get(0)?,
                    day: row.get(1)?,
                    cents,
                    free: cents + given,
                    purpose: row.get(3)?,
                    ticked: false,
                })
            },
        )?
        .collect::<rusqlite::Result<_>>()?;
    found.retain(|transfer| transfer.free > 0);
    tick_the_likely(invoice, &mut found);
    Ok(found)
}

/// Ticks the transfers that look like money for this invoice: their purpose shares a word with it, all of them
/// make a share of the gross, or one alone does.
fn tick_the_likely(invoice: &Invoice, transfers: &mut [Transfer]) {
    let all: i64 = transfers.iter().map(|transfer| transfer.free).sum();
    let together = !transfers.is_empty() && is_a_share(invoice.gross, all);
    for transfer in transfers {
        let named = words_of(&transfer.purpose)
            .iter()
            .any(|word| invoice.words.contains(word));
        transfer.ticked = named || together || is_a_share(invoice.gross, transfer.free);
    }
}

fn is_a_share(gross: i64, cents: i64) -> bool {
    (1..=parameters::MAX_SHARERS)
        .any(|sharers| (cents - gross / sharers).abs() <= parameters::NEAR_CENTS)
}

/// Whether a name is a person's: a few words of letters, no legal form, no payment service.
fn person_name(name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().collect();
    WORDS_OF_A_PERSONS_NAME.contains(&words.len())
        && words.iter().all(|word| {
            word.chars().filter(|c| c.is_alphabetic()).count() >= MIN_LETTERS_OF_A_NAME_WORD
                && word
                    .chars()
                    .all(|c| c.is_alphabetic() || c == '-' || c == '.' || c == '\'')
        })
        && !crate::readers::name::has_legal_form(name)
        && !crate::categorize::payment_service(name)
}

fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= crate::links::parameters::MIN_WORD)
        .filter(|word| word.chars().any(char::is_alphabetic))
        .filter(|word| !crate::links::parameters::COMMON_WORDS.contains(word))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests;
