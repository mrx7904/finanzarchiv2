//! An invoice another person paid for the owner (FA-97, #166). The owner says who paid it and which of the owner's
//! transfers to that person gave money back for it. The invoice then counts as paid by that person, and each transfer
//! is a link with the rule `reimbursement` and the cents it gives this invoice: the owner's share. Nothing here is
//! decided by a rule, the archive only asks (knowledge/decision-payments.md, "Paid by someone else").

use std::collections::HashMap;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

/// The owner said who paid the invoice.
pub const RULE: &str = "paid-by.owner:1";
/// The rule of a link from such an invoice to a transfer of the owner to the person who paid it.
pub const RULE_LINK: &str = "reimbursement";
/// The field under which the owner answers "Nein": nobody else paid it, and the archive asks no more.
pub const NOT_OTHER: &str = "paid_by_none";

/// The parameters, in one place.
pub mod parameters {
    /// Days before the date of the invoice a transfer to the person may lie: money given in advance.
    pub const DAYS_BEFORE: i64 = 30;
    /// Days after the due day a transfer may lie: a trip paid back in parts over months.
    pub const DAYS_AFTER_DUE: i64 = 120;
    /// An invoice overdue for this many days is asked about.
    pub const ASK_AFTER_DAYS: i64 = 30;
    /// Transfers that make the gross or a half, third or quarter of it within this many cents are ticked first.
    pub const NEAR_CENTS: i64 = 100;
    /// A word shorter than this tells nothing of an invoice.
    pub const MIN_WORD: usize = 4;
}

/// What an invoice brings to the offer.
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

fn day(text: &str) -> Option<Date> {
    text.get(..10)?.parse().ok()
}

fn plus(day: Date, days: i64) -> Date {
    day.checked_add(jiff::Span::new().days(days)).unwrap_or(day)
}

fn words_of(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().count() >= parameters::MIN_WORD)
        .filter(|word| word.chars().any(char::is_alphabetic))
        .filter(|word| !crate::links::parameters::COMMON_WORDS.contains(word))
        .map(str::to_owned)
        .collect()
}

/// A filed invoice with a gross, its days as `invoices::payments` takes them, and the window of its transfers.
fn invoice(conn: &Connection, document: i64) -> rusqlite::Result<Option<Invoice>> {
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
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
    let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
    let Some(gross) = get("gross")
        .and_then(|value| value.parse::<i64>().ok())
        .filter(|gross| *gross > 0)
    else {
        return Ok(None);
    };
    let Some(issued) = get("invoice_date")
        .and_then(|value| day(&value))
        .or_else(|| day(&imported_at))
    else {
        return Ok(None);
    };
    let due = get("due_date")
        .and_then(|value| day(&value))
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

/// Whether a name is a person's: two to four words of letters, no legal form, no payment service. The name of a
/// party has lost its legal form, so the spellings the bank and the documents printed are asked as well.
fn person_name(name: &str) -> bool {
    let words: Vec<&str> = name.split_whitespace().collect();
    (2..=4).contains(&words.len())
        && words.iter().all(|word| {
            word.chars().filter(|c| c.is_alphabetic()).count() >= 2
                && word
                    .chars()
                    .all(|c| c.is_alphabetic() || c == '-' || c == '.' || c == '\'')
        })
        && !crate::readers::name::has_legal_form(name)
        && !crate::categorize::payment_service(name)
}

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
    let rows: Vec<(i64, String, bool, Option<String>)> = conn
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
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .filter(|(_, name, _, spellings)| {
            person_name(name)
                && spellings
                    .as_deref()
                    .unwrap_or_default()
                    .lines()
                    .all(|spelling| {
                        !crate::readers::name::has_legal_form(spelling)
                            && !crate::categorize::payment_service(spelling)
                    })
        })
        .filter(|(_, name, _, _)| {
            let plain = name
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_lowercase();
            !own_names.contains(&plain)
        })
        .map(|(party, name, plain, _)| Payer { party, name, plain })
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

/// The owner's transfers to a person in the window of an invoice that still have money to give, oldest first. A
/// transfer a rule linked to a document of its own is taken, a part given to another invoice is not free.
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
    suggest(invoice, &mut found);
    Ok(found)
}

/// Whether an amount is the gross or a half, third or quarter of it within 1 €.
fn a_share(gross: i64, cents: i64) -> bool {
    (1..=4).any(|parts| (cents - gross / parts).abs() <= parameters::NEAR_CENTS)
}

/// Ticks the transfers that look like money for this invoice: their purpose shares a word with it, all of them make
/// the gross or a half, third or quarter of it, or one alone does.
fn suggest(invoice: &Invoice, transfers: &mut [Transfer]) {
    let all: i64 = transfers.iter().map(|transfer| transfer.free).sum();
    let together = !transfers.is_empty() && a_share(invoice.gross, all);
    for transfer in transfers {
        let named = words_of(&transfer.purpose)
            .iter()
            .any(|word| invoice.words.contains(word));
        transfer.ticked = named || together || a_share(invoice.gross, transfer.free);
    }
}

/// A person with the transfers the dialog lists under it.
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

/// Whether an invoice can be marked: nothing paid it yet, neither a booking, a receipt, another person nor an
/// account without statements (#167).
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

/// The persons and their transfers for an invoice, none when it is no filed invoice with a gross.
pub fn offer(conn: &Connection, document: i64) -> rusqlite::Result<Option<Offer>> {
    let Some(invoice) = invoice(conn, document)? else {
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

/// Why a mark was not taken. German, for the owner.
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

/// The owner's decision: `party` paid the invoice, and the ticked transfers gave money back for it. Each transfer
/// gives what it still has, the oldest first, until the gross is reached, so the parts never exceed a transfer nor
/// the gross. None ticked: the owner paid nothing back. Returns the owner's share in cents.
pub fn mark(
    conn: &Connection,
    document: i64,
    party: i64,
    bookings: &[i64],
    now: Timestamp,
) -> Result<i64, MarkError> {
    let tx = conn.unchecked_transaction()?;
    let Some(invoice) = invoice(&tx, document)? else {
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
    let mut left = invoice.gross;
    let mut parts: Vec<(i64, i64)> = Vec::new();
    for transfer in offered
        .iter()
        .filter(|transfer| bookings.contains(&transfer.booking))
    {
        let part = transfer.free.min(left);
        if part <= 0 {
            continue;
        }
        left -= part;
        parts.push((transfer.booking, part));
    }
    let share = invoice.gross - left;
    tx.execute(
        "INSERT INTO paid_by (document_id, party_id, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            document,
            party,
            RULE,
            json!({ "party": party, "name": payer.name, "gross": invoice.gross, "share": share, "bookings": parts.iter().map(|(booking, _)| *booking).collect::<Vec<_>>() }).to_string(),
            now.to_string()
        ],
    )?;
    for (booking, part) in &parts {
        tx.execute(
            "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                document,
                booking,
                // Money out, as every link of an invoice.
                -part,
                RULE_LINK,
                json!({ "party": party, "part": part, "gross": invoice.gross }).to_string(),
                now.to_string()
            ],
        )?;
    }
    // A question about its booking is answered by the decision.
    tx.execute(
        "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
        [document],
    )?;
    tx.commit()?;
    Ok(share)
}

/// "Rückgängig": nobody else paid the invoice, its transfers are free again and it is open as before. The undone
/// decision stays, so the archive does not ask about this invoice again. Returns whether there was one.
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
    /// When the owner decided, as stored.
    pub decided_at: String,
}

/// A decision as read: document, party, its name, when decided, the day of the last transfer, the share.
type PaidRow = (i64, i64, String, String, Option<String>, i64);

/// The invoices another person paid, by document.
pub fn payers(conn: &Connection) -> rusqlite::Result<HashMap<i64, Paid>> {
    let rows: Vec<PaidRow> = conn
        .prepare(
            "SELECT pb.document_id, pb.party_id, p.name, pb.decided_at,
                    (SELECT max(b.day) FROM links l JOIN bookings b ON b.id = l.booking_id
                      WHERE l.document_id = pb.document_id AND l.rule = ?1 AND l.undone_at IS NULL),
                    (SELECT coalesce(-sum(l.cents), 0) FROM links l
                      WHERE l.document_id = pb.document_id AND l.rule = ?1 AND l.undone_at IS NULL)
             FROM paid_by pb JOIN parties p ON p.id = pb.party_id WHERE pb.undone_at IS NULL",
        )?
        .query_map([RULE_LINK], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(rows
        .into_iter()
        .map(|(document, party, name, decided_at, last, share)| {
            let decided = decided_at
                .parse::<Timestamp>()
                .ok()
                // The owner's day (#140), not the day of UTC.
                .map(|at| at.to_zoned_datetime(jiff::tz::TimeZone::system()).date())
                .or_else(|| day(&decided_at));
            (
                document,
                Paid {
                    party,
                    name,
                    day: last.as_deref().and_then(day).or(decided),
                    share,
                    decided_at,
                },
            )
        })
        .collect())
}

/// An invoice the archive asks about in "Prüfen": did this person pay it?
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub document: i64,
    pub party: i64,
    pub name: String,
    /// The transfers to the person in the window, the ticked first, then by day.
    pub transfers: Vec<Transfer>,
}

/// The invoices asked about (#166, Required 5), oldest due day first: overdue for 30 days, no booking of its amount in
/// the days `links::find` looks at, transfers to exactly one private person in its window, and no answer yet (a
/// decision, also an undone one, or "Nein"). An invoice whose booking is asked about waits for that answer first.
/// Nothing is decided here.
pub fn questions(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Asked>> {
    let mut overdue: Vec<(Date, i64)> = crate::invoices::payments(conn, today)?
        .into_iter()
        .filter_map(|(document, payment)| match payment {
            crate::invoices::Payment::Overdue { due }
                if plus(due, parameters::ASK_AFTER_DAYS) <= today =>
            {
                Some((due, document))
            }
            _ => None,
        })
        .collect();
    if overdue.is_empty() {
        return Ok(Vec::new());
    }
    overdue.sort();
    // A person the archive asks about by itself has no category of a shop.
    let people: Vec<Payer> = persons(conn)?
        .into_iter()
        .filter(|payer| payer.plain)
        .collect();
    if people.is_empty() {
        return Ok(Vec::new());
    }
    let mut asked = Vec::new();
    for (_, document) in overdue {
        let answered: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM paid_by WHERE document_id = ?1)
                 OR EXISTS (SELECT 1 FROM field_values WHERE document_id = ?1 AND reader = 'owner' AND field = ?2)
                 OR EXISTS (SELECT 1 FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL)",
            params![document, NOT_OTHER],
            |row| row.get(0),
        )?;
        if answered {
            continue;
        }
        let Some(invoice) = invoice(conn, document)? else {
            continue;
        };
        // The days of `links::find`: a booking of the amount there is the question of "Zahlung zuordnen".
        let booked: bool = conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM bookings b WHERE b.amount_cents = ?1 AND b.replaced_by IS NULL AND b.day >= ?2 AND b.day <= ?3
                 AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))",
            params![
                -invoice.gross,
                plus(invoice.issued, -crate::links::parameters::DAYS_BEFORE).to_string(),
                plus(invoice.due.max(invoice.issued), crate::links::parameters::DAYS_AFTER).to_string()
            ],
            |row| row.get(0),
        )?;
        if booked {
            continue;
        }
        let mut with_transfers = Vec::new();
        for payer in &people {
            let found = transfers(conn, payer.party, &invoice)?;
            if !found.is_empty() {
                with_transfers.push((payer, found));
            }
        }
        let [(payer, found)] = with_transfers.as_mut_slice() else {
            continue;
        };
        // Stable: by day inside the ticked and inside the others.
        found.sort_by_key(|transfer| !transfer.ticked);
        asked.push(Asked {
            document,
            party: payer.party,
            name: payer.name.clone(),
            transfers: std::mem::take(found),
        });
    }
    Ok(asked)
}

#[cfg(test)]
mod tests;
