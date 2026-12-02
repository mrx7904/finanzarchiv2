//! Documents linked to the bookings that paid them (FA-29, #24). Rules with stable ids, the surest
//! first, each link a decision with the values it saw, which "Rückgängig" takes back. Where more
//! than one booking fits, the document waits as a question in "Prüfen".

use std::collections::BTreeMap;

use jiff::Timestamp;
use jiff::civil::Date;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::kinds::Kind;

/// The invoice number stands in the purpose and the amount fits. One booking may pay several
/// invoices whose numbers it names, when their sum is its amount to the cent.
pub const RULE_NUMBER: &str = "link.number:1";
/// The amount with the party, within the days around the invoice.
pub const RULE_PARTY_AMOUNT: &str = "link.party-amount:1";
/// The amount within the days, and a word of the sender's name in the booking's other side or
/// purpose: the bank spells the party otherwise than the document.
pub const RULE_AMOUNT_NAME: &str = "link.amount-name:1";
/// A payslip's Netto from its employer, in its month or the first days after it.
pub const RULE_PAYSLIP: &str = "link.payslip:1";
/// The owner chose the booking in "Prüfen".
pub const RULE_OWNER: &str = "link.owner:1";
/// Of several bookings of the amount that name the party or the sender, the nearest to the
/// document's date, the next one 20 days further or more (#156): a subscription's booking of this
/// month beside the next month's.
pub const RULE_NEAREST: &str = "link.nearest:1";
/// A receipt paid over PayPal and the one PayPal booking of its amount in its days (#156).
pub const RULE_PAYPAL: &str = "link.paypal:1";
/// The other document of a pair of an invoice and its receipt takes the same booking (#156).
pub const RULE_PAIR: &str = "link.pair:1";

/// The parameters of the rules, in one place.
pub mod parameters {
    /// Days before the invoice date a payment may lie (paid in advance, a direct debit).
    pub const DAYS_BEFORE: i64 = 5;
    /// Days after the due date, or after the invoice date without one, a payment may lie.
    pub const DAYS_AFTER: i64 = 45;
    /// Days into the next month a salary may be paid.
    pub const SALARY_DAYS_AFTER_MONTH: i64 = 10;
    /// An invoice number shorter than this is too common to find in a purpose.
    pub const MIN_NUMBER: usize = 4;
    /// A word of a name shorter than this is too common to tell a party.
    pub const MIN_WORD: usize = 4;
    /// At most this many bookings are offered in a question.
    pub const MAX_CANDIDATES: usize = 5;
    /// Words of a name that tell no party: they stand in the names of payment services and their
    /// branches (a payment service's "Payment" beside a shop's "Payment GmbH", #156).
    pub const COMMON_WORDS: &[&str] = &[
        "payment",
        "payments",
        "europe",
        "european",
        "deutschland",
        "germany",
        "ireland",
        "limited",
        "services",
        "service",
        "international",
        "online",
        "group",
        "holding",
        "company",
    ];
    /// How much further than the nearest the next booking must lie for the nearest to be sure: a
    /// subscription's next booking lies a month on, two payments of one bill lie closer (#156).
    pub const NEAREST_GAP: i32 = 20;
    /// A booking this many percent off a document's amount is asked about, never linked (#163): a
    /// discount, a conversion of currency, a part rounded otherwise.
    pub const NEAR_PERCENT: i64 = 3;
    /// A payment service's fee, its share of the amount in hundredths of a percent and its fixed
    /// part in cents: a booking off by no more than both together is asked about as well (#163).
    pub const FEE_SHARE: i64 = 249;
    pub const FEE_FIXED: i64 = 39;
    /// More documents than this named by one booking are matched only as all of them or as one:
    /// every choice of some of them is tried, and their number doubles with each document.
    pub const MAX_NAMED: usize = 12;
}

/// Whether an amount is not the expected one but near it (#163): the same direction, and off by at
/// most 3 % or by a payment service's fee. Such a booking is asked about, never linked by itself.
pub fn near(expected: i64, actual: i64) -> bool {
    if expected == actual || expected == 0 || expected.signum() != actual.signum() {
        return false;
    }
    let amount = expected.abs();
    let percent = amount.saturating_mul(parameters::NEAR_PERCENT) / 100;
    let fee = (amount.saturating_mul(parameters::FEE_SHARE) / 10_000)
        .saturating_add(parameters::FEE_FIXED);
    (actual - expected).abs() <= percent.max(fee)
}

/// What a document brings to the rules.
struct Document {
    id: i64,
    kind: Kind,
    party: Option<i64>,
    cents: i64,
    number: Option<String>,
    /// The order number, which a shop's booking names in place of the invoice's (#32).
    order: Option<String>,
    /// The words of the sender's or employer's name that may tell its bookings.
    words: Vec<String>,
    /// The day of the document: an invoice's date, a payslip's last day of its month.
    on: Date,
    /// Paid over PayPal, as its mail says (#32).
    paypal: bool,
    from: Date,
    until: Date,
}

/// The documents among those a booking names whose amounts make its own (#163): one invoice of an
/// order with several, or some of them. The fewest documents win, then the earliest, so the same
/// archive gives the same links.
fn paid_by<'a>(named: &[&'a Document], cents: i64) -> Option<Vec<&'a Document>> {
    if named.len() > parameters::MAX_NAMED {
        let all: i64 = named.iter().map(|document| document.cents).sum();
        return if all == cents {
            Some(named.to_vec())
        } else {
            named
                .iter()
                .find(|document| document.cents == cents)
                .map(|document| vec![*document])
        };
    }
    let mut best: Option<Vec<usize>> = None;
    for chosen in 1_u32..(1_u32 << named.len()) {
        let picked: Vec<usize> = (0..named.len())
            .filter(|index| (chosen >> *index) & 1 == 1)
            .collect();
        let sum: i64 = picked.iter().map(|index| named[*index].cents).sum();
        if sum != cents {
            continue;
        }
        let better = match &best {
            Some(have) => (picked.len(), &picked) < (have.len(), have),
            None => true,
        };
        if better {
            best = Some(picked);
        }
    }
    best.map(|picked| picked.into_iter().map(|index| named[index]).collect())
}

fn alnum(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

fn day(text: &str) -> Option<Date> {
    text.parse().ok()
}

fn plus(day: Date, days: i64) -> Date {
    day.checked_add(jiff::Span::new().days(days)).unwrap_or(day)
}

/// The filed invoices, receipts and payslips without a link whose question the owner has not
/// answered (an answered question, or a link undone, leaves a document to the owner), with what
/// the rules need. A question still open is decided again (#156).
fn open_documents(conn: &Connection) -> rusqlite::Result<Vec<Document>> {
    let rows: Vec<(i64, String, Option<i64>)> = conn
        .prepare(
            "SELECT id, kind, party_id FROM documents d WHERE state = 'filed' AND kind IN ('invoice', 'receipt', 'payslip')
             AND NOT EXISTS (SELECT 1 FROM links l WHERE l.document_id = d.id AND l.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM paid_by o WHERE o.document_id = d.id AND o.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = d.id AND q.answered_at IS NOT NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut documents = Vec::new();
    for (id, kind, party) in rows {
        let kind = Kind::from_code(&kind);
        let chosen = crate::checks::chosen(&crate::checks::values(conn, id)?);
        let get = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
        let words: Vec<String> = get("sender")
            .or_else(|| get("employer"))
            .map(|name| {
                crate::naming::without_legal_form(&name)
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|word| word.chars().count() >= parameters::MIN_WORD)
                    .filter(|word| !parameters::COMMON_WORDS.contains(word))
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let document = if kind == Kind::Payslip {
            let (Some(cents), Some(month)) = (
                get("auszahlung")
                    .or_else(|| get("netto"))
                    .and_then(|v| v.parse().ok()),
                get("period"),
            ) else {
                continue;
            };
            let Some(first) = day(&format!("{month}-01")) else {
                continue;
            };
            let last = first.last_of_month();
            Document {
                id,
                kind,
                party,
                cents,
                number: None,
                order: None,
                words,
                on: last,
                paypal: false,
                from: first,
                until: plus(last, parameters::SALARY_DAYS_AFTER_MONTH),
            }
        } else {
            let Some(cents) = get("gross").and_then(|v| v.parse::<i64>().ok()) else {
                continue;
            };
            let Some(issued) = get("invoice_date").and_then(|v| day(&v)) else {
                continue;
            };
            let due = get("due_date").and_then(|v| day(&v)).unwrap_or(issued);
            Document {
                id,
                kind,
                party,
                // An invoice is paid by money out.
                cents: -cents,
                number: get("invoice_number")
                    .filter(|number| alnum(number).len() >= parameters::MIN_NUMBER),
                order: get("order_number")
                    .filter(|number| alnum(number).len() >= parameters::MIN_NUMBER),
                words,
                on: issued,
                paypal: get(crate::readers::paypal::VIA).is_some(),
                from: plus(issued, -parameters::DAYS_BEFORE),
                until: plus(due.max(issued), parameters::DAYS_AFTER),
            }
        };
        documents.push(document);
    }
    // A fixed order (#163): of two documents of one amount the earlier takes the booking, at every pass.
    documents.sort_by_key(|document| (document.on, document.id));
    Ok(documents)
}

/// A row of a booking as read: id, day, amount, party, purpose, other side.
type BookingRow = (i64, String, i64, Option<i64>, String, Option<String>);

/// A booking asked about: id, day, amount in cents, other side.
pub type Candidate = (i64, String, i64, Option<String>);

/// A booking the rules may link: not replaced, no move, not linked yet.
#[derive(Clone)]
struct Booking {
    id: i64,
    day: Date,
    cents: i64,
    party: Option<i64>,
    purpose: String,
}

fn free_bookings(conn: &Connection) -> rusqlite::Result<Vec<Booking>> {
    let rows: Vec<BookingRow> = conn
        .prepare(
            "SELECT id, day, amount_cents, party_id, purpose, other_side FROM bookings b WHERE replaced_by IS NULL AND (made_by IS NULL OR made_by = 'owner')
             AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
             AND NOT EXISTS (SELECT 1 FROM booking_pairs p WHERE (p.out_booking = b.id OR p.in_booking = b.id) AND p.undone_at IS NULL)",
        )?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?, row.get(5)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut bookings: Vec<Booking> = rows
        .into_iter()
        .filter_map(|(id, on, cents, party, purpose, other)| {
            Some(Booking {
                id,
                day: day(&on)?,
                cents,
                party,
                purpose: format!("{} {purpose}", other.unwrap_or_default()),
            })
        })
        .collect();
    // A fixed order (#163), which the candidates of a question keep.
    bookings.sort_by_key(|booking| (booking.day, booking.id));
    Ok(bookings)
}

fn link(
    conn: &Connection,
    document: i64,
    booking: i64,
    cents: i64,
    rule: &str,
    inputs: serde_json::Value,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO links (document_id, booking_id, cents, rule, inputs, decided_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![document, booking, cents, rule, inputs.to_string(), now.to_string()],
    )?;
    Ok(())
}

/// Runs the rules over every filed document without a link. Returns the links made and the
/// questions asked.
pub fn find(conn: &Connection, now: Timestamp) -> rusqlite::Result<(usize, usize)> {
    // A receipt and its invoice stand for one payment (#163): the one without a link takes the
    // other's booking before any rule looks for one of its own amount.
    let mut made = crate::payments::share_bookings(conn, now)?;
    let documents = open_documents(conn)?;
    let mut bookings = free_bookings(conn)?;
    let mut linked: Vec<i64> = Vec::new();
    let mut used: Vec<i64> = Vec::new();
    // 1. Numbers in a purpose: the documents a booking names, when their amounts make its own.
    let mut by_booking: BTreeMap<i64, Vec<&Document>> = BTreeMap::new();
    for document in documents
        .iter()
        .filter(|document| document.number.is_some() || document.order.is_some())
    {
        let numbers: Vec<String> = [&document.number, &document.order]
            .into_iter()
            .flatten()
            .map(|number| alnum(number))
            .collect();
        for booking in &bookings {
            let purpose = alnum(&booking.purpose);
            if numbers
                .iter()
                .any(|number| purpose.contains(number.as_str()))
                && booking.day >= document.from
                && booking.day <= document.until
            {
                by_booking.entry(booking.id).or_default().push(document);
            }
        }
    }
    // The bookings in their order, each against the documents it names that no booking before it
    // paid (#163): an order's shipments are charged one by one, each naming the order.
    for found in &bookings {
        let Some(named) = by_booking.get(&found.id) else {
            continue;
        };
        let free: Vec<&Document> = named
            .iter()
            .copied()
            .filter(|document| !linked.contains(&document.id))
            .collect();
        let Some(paid) = paid_by(&free, found.cents) else {
            continue;
        };
        for document in paid {
            link(
                conn,
                document.id,
                found.id,
                document.cents,
                RULE_NUMBER,
                json!({ "number": document.number, "cents": document.cents, "day": found.day.to_string() }),
                now,
            )?;
            linked.push(document.id);
            conn.execute(
                "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                [document.id],
            )?;
            made += 1;
        }
        used.push(found.id);
    }
    bookings.retain(|booking| !used.contains(&booking.id));
    // 2. The amount with the party in the days, or a payslip's Netto from its employer.
    let mut questions = 0;
    // An invoice and its receipt, each the other's partner (#156).
    crate::payments::pair_by_number(conn, now)?;
    let partner = partners(conn)?;
    for document in &documents {
        if linked.contains(&document.id) {
            continue;
        }
        // The invoice of a pair whose receipt shows another amount waits for its receipt (#163): the receipt is what
        // was paid, and the invoice's own amount would find next month's booking.
        if document.kind == Kind::Invoice
            && let Some(receipt) = partner
                .get(&document.id)
                .and_then(|other| documents.iter().find(|open| open.id == *other))
            && receipt.kind == Kind::Receipt
            && receipt.cents != document.cents
        {
            continue;
        }
        let in_days: Vec<&Booking> = bookings
            .iter()
            .filter(|booking| {
                booking.cents == document.cents
                    && booking.day >= document.from
                    && booking.day <= document.until
            })
            .collect();
        let by_party: Vec<&Booking> = in_days
            .iter()
            .copied()
            .filter(|booking| document.party.is_some() && booking.party == document.party)
            .collect();
        let by_name: Vec<&Booking> = in_days
            .iter()
            .copied()
            .filter(|booking| {
                let text = alnum(&booking.purpose);
                document
                    .words
                    .iter()
                    .any(|word| text.contains(&alnum(word)))
            })
            .collect();
        // The nearest of several that name the party or the sender, when the next is a week further (#156).
        let nearest = |named: &[&Booking]| -> Option<Booking> {
            if named.len() < 2 || document.kind == Kind::Payslip {
                return None;
            }
            let mut by_distance: Vec<(i32, &Booking)> = named
                .iter()
                .map(|booking| ((booking.day - document.on).get_days().abs(), *booking))
                .collect();
            by_distance.sort_by_key(|(distance, _)| *distance);
            let [(first, one), (second, _), ..] = by_distance[..] else {
                return None;
            };
            (second - first >= parameters::NEAREST_GAP).then(|| one.clone())
        };
        // A PayPal receipt and the one PayPal booking of its amount in its days (#156).
        let paypal: Vec<&Booking> = in_days
            .iter()
            .copied()
            .filter(|booking| document.paypal && booking.purpose.to_lowercase().contains("paypal"))
            .collect();
        let sure = match (by_party.as_slice(), by_name.as_slice()) {
            ([one], _) => Some((
                (*one).clone(),
                if document.kind == Kind::Payslip {
                    RULE_PAYSLIP
                } else {
                    RULE_PARTY_AMOUNT
                },
            )),
            ([], [one]) => Some(((*one).clone(), RULE_AMOUNT_NAME)),
            _ => None,
        }
        .or_else(|| nearest(&by_party).map(|one| (one, RULE_NEAREST)))
        .or_else(|| nearest(&by_name).map(|one| (one, RULE_NEAREST)))
        .or_else(|| match paypal.as_slice() {
            [one] => Some(((*one).clone(), RULE_PAYPAL)),
            _ => None,
        });
        if let Some((one, rule)) = sure {
            let booking = one.id;
            link(
                conn,
                document.id,
                booking,
                document.cents,
                rule,
                json!({ "party": document.party, "cents": document.cents, "day": one.day.to_string() }),
                now,
            )?;
            linked.push(document.id);
            // A question still open is answered by the link (#156).
            conn.execute(
                "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                [document.id],
            )?;
            // The other of an invoice and its receipt was paid by the same booking (#156).
            if let Some(&other) = partner.get(&document.id)
                && !linked.contains(&other)
                && documents.iter().any(|open| open.id == other)
            {
                link(
                    conn,
                    other,
                    booking,
                    document.cents,
                    RULE_PAIR,
                    json!({ "pair": document.id }),
                    now,
                )?;
                linked.push(other);
                conn.execute(
                    "DELETE FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
                    [other],
                )?;
                made += 1;
            }
            bookings.retain(|candidate| candidate.id != booking);
            made += 1;
        } else if !in_days.is_empty() {
            // The amount fits in the days, but no rule is sure which booking it is: the owner says.
            let candidates: Vec<i64> = in_days
                .iter()
                .take(parameters::MAX_CANDIDATES)
                .map(|booking| booking.id)
                .collect();
            conn.execute(
                "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (document_id) DO UPDATE SET candidates = excluded.candidates, answered_at = NULL",
                params![document.id, json!(candidates).to_string(), now.to_string()],
            )?;
            questions += 1;
        } else {
            // No booking of the amount, but one near it (#163): a fee, a discount, another currency. It is asked
            // about, the one that names the document first, then the nearest amount.
            let names = |booking: &Booking| {
                let text = alnum(&booking.purpose);
                (document.party.is_some() && booking.party == document.party)
                    || document
                        .words
                        .iter()
                        .any(|word| text.contains(&alnum(word)))
                    || (document.paypal && booking.purpose.to_lowercase().contains("paypal"))
            };
            let mut close: Vec<&Booking> = bookings
                .iter()
                .filter(|booking| {
                    near(document.cents, booking.cents)
                        && booking.day >= document.from
                        && booking.day <= document.until
                })
                .collect();
            if close.is_empty() {
                continue;
            }
            close.sort_by_key(|booking| {
                (
                    !names(booking),
                    (booking.cents - document.cents).abs(),
                    booking.day,
                    booking.id,
                )
            });
            let candidates: Vec<i64> = close
                .iter()
                .take(parameters::MAX_CANDIDATES)
                .map(|booking| booking.id)
                .collect();
            conn.execute(
                "INSERT INTO link_questions (document_id, candidates, asked_at) VALUES (?1, ?2, ?3)
                 ON CONFLICT (document_id) DO UPDATE SET candidates = excluded.candidates, answered_at = NULL",
                params![document.id, json!(candidates).to_string(), now.to_string()],
            )?;
            questions += 1;
        }
    }
    // A receipt linked by its number in this pass gives its booking to its invoice as well (#163).
    made += crate::payments::share_bookings(conn, now)?;
    Ok((made, questions))
}

/// The other document of each pair of an invoice and its receipt, both ways.
fn partners(conn: &Connection) -> rusqlite::Result<BTreeMap<i64, i64>> {
    let rows: Vec<(i64, i64)> = conn
        .prepare("SELECT receipt_id, invoice_id FROM receipts_of WHERE undone_at IS NULL")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut found = BTreeMap::new();
    for (receipt, invoice) in rows {
        found.insert(receipt, invoice);
        found.insert(invoice, receipt);
    }
    Ok(found)
}

/// The owner's answer to a link question: the booking that paid it, or none.
pub fn answer(
    conn: &Connection,
    document: i64,
    booking: Option<i64>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    let tx = conn.unchecked_transaction()?;
    // A document linked meanwhile, or a booking that no longer counts, is linked no more (#137): the question was a
    // snapshot, and a document would stand with two live links.
    let free: bool = tx.query_row(
        "SELECT NOT EXISTS (SELECT 1 FROM links WHERE document_id = ?1 AND undone_at IS NULL)",
        [document],
        |row| row.get(0),
    )?;
    let counts = |booking: i64| -> rusqlite::Result<bool> {
        tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM bookings WHERE id = ?1 AND replaced_by IS NULL)",
            [booking],
            |row| row.get(0),
        )
    };
    // A candidate that gave way to a twin since it was offered is that twin (#151); one that went is no answer, the
    // question goes so the rules look again, rather than reading as "unpaid".
    let booking = match booking {
        Some(booking) if !counts(booking)? => {
            let twin: Option<i64> = tx
                .query_row(
                    "SELECT replaced_by FROM bookings WHERE id = ?1 AND replaced_by <> id",
                    [booking],
                    |row| row.get(0),
                )
                .optional()?;
            if twin.is_none() {
                tx.execute(
                    "DELETE FROM link_questions WHERE document_id = ?1",
                    [document],
                )?;
                tx.commit()?;
                return Ok(());
            }
            twin
        }
        other => other,
    };
    if let Some(booking) = booking.filter(|_| free)
        && counts(booking)?
    {
        let cents: i64 = tx.query_row(
            "SELECT amount_cents FROM bookings WHERE id = ?1",
            [booking],
            |row| row.get(0),
        )?;
        link(
            &tx,
            document,
            booking,
            cents,
            RULE_OWNER,
            json!({ "chosen": booking }),
            now,
        )?;
    }
    tx.execute(
        "UPDATE link_questions SET answered_at = ?2 WHERE document_id = ?1",
        params![document, now.to_string()],
    )?;
    tx.commit()?;
    Ok(())
}

/// The bookings asked about for a document, with their day, amount and other side.
pub fn question(conn: &Connection, document: i64) -> rusqlite::Result<Option<Vec<Candidate>>> {
    let candidates: Option<String> = conn
        .query_row(
            "SELECT candidates FROM link_questions WHERE document_id = ?1 AND answered_at IS NULL",
            [document],
            |row| row.get(0),
        )
        .optional()?;
    let Some(candidates) = candidates else {
        return Ok(None);
    };
    let ids: Vec<i64> = serde_json::from_str(&candidates).unwrap_or_default();
    let mut found = Vec::new();
    for id in ids {
        if let Some(row) = conn
            .query_row(
                "SELECT id, day, amount_cents, other_side FROM bookings WHERE id = ?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?
        {
            found.push(row);
        }
    }
    Ok(Some(found))
}

/// By how many cents the first booking asked about misses the document's amount (#163), none when
/// it is the amount: "Betrag weicht um … ab" in the question.
pub fn difference(conn: &Connection, document: i64) -> rusqlite::Result<Option<i64>> {
    let Some(first) = question(conn, document)?.and_then(|asked| asked.first().cloned()) else {
        return Ok(None);
    };
    let kind: String = conn.query_row(
        "SELECT kind FROM documents WHERE id = ?1",
        [document],
        |row| row.get(0),
    )?;
    let chosen = crate::checks::chosen(&crate::checks::values(conn, document)?);
    let get = |field: &str| {
        chosen
            .get(field)
            .and_then(|seen| seen.value.parse::<i64>().ok())
    };
    let expected = if Kind::from_code(&kind) == Kind::Payslip {
        get("auszahlung").or_else(|| get("netto"))
    } else {
        get("gross")
    };
    Ok(expected
        .map(|cents| (first.2.abs() - cents.abs()).abs())
        .filter(|difference| *difference != 0))
}

/// The field under which the owner leaves a document without a date (#163).
pub const NO_DATE: &str = "no_date";

/// The filed invoices and receipts with an amount and no date (#163), oldest first: without a date
/// no rule finds their booking, so the owner is asked for it. One the owner linked, answered or
/// left without a date is not asked.
pub fn undated(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT d.id FROM documents d WHERE d.state = 'filed' AND d.kind IN ('invoice', 'receipt')
         AND EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = 'gross')
         AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.field = 'invoice_date')
         AND NOT EXISTS (SELECT 1 FROM field_values v WHERE v.document_id = d.id AND v.reader = 'owner' AND v.field = ?1)
         AND NOT EXISTS (SELECT 1 FROM links l WHERE l.document_id = d.id AND l.undone_at IS NULL)
         AND NOT EXISTS (SELECT 1 FROM paid_by o WHERE o.document_id = d.id AND o.undone_at IS NULL)
         AND NOT EXISTS (SELECT 1 FROM link_questions q WHERE q.document_id = d.id AND q.answered_at IS NOT NULL)
         ORDER BY d.imported_at, d.id",
    )?
    .query_map([NO_DATE], |row| row.get(0))?
    .collect()
}

/// The documents with an open link question.
pub fn asked(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare("SELECT document_id FROM link_questions WHERE answered_at IS NULL ORDER BY asked_at, document_id")?
        .query_map([], |row| row.get(0))?
        .collect()
}

/// "Rückgängig": the link is no more, and the rules do not make it again.
pub fn undo(conn: &Connection, link: i64, now: Timestamp) -> rusqlite::Result<bool> {
    let changed = conn.execute(
        "UPDATE links SET undone_at = ?2 WHERE id = ?1 AND undone_at IS NULL",
        params![link, now.to_string()],
    )?;
    if changed > 0 {
        // The document is answered as unpaid, so the rules leave it alone.
        let (document, rule): (i64, String) = conn.query_row(
            "SELECT document_id, rule FROM links WHERE id = ?1",
            [link],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )?;
        // A transfer taken back from an invoice another person paid (#166) only lowers the owner's share: the
        // invoice keeps its payer, and no rule looks at it anyway.
        if rule == crate::paid_by::RULE_LINK {
            return Ok(true);
        }
        conn.execute(
            "INSERT INTO link_questions (document_id, candidates, asked_at, answered_at) VALUES (?1, '[]', ?2, ?2)
             ON CONFLICT (document_id) DO UPDATE SET answered_at = excluded.answered_at",
            params![document, now.to_string()],
        )?;
    }
    Ok(changed > 0)
}

#[cfg(test)]
mod tests;
