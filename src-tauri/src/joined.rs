//! What belongs together: everything the archive joined to a document or a booking, each join with the rule that
//! made it, for the picture "Zusammenhang". The window only draws: every thing and every line comes from here.
//!
//! From the thing asked, documents and bookings are followed through their links, receipts and moves, as far as
//! [`MAX_THINGS`] things. A statement, an account, a party, an order and a tax assignment end a path, since a
//! statement joins hundreds of bookings that do not belong to this one.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use rusqlite::{Connection, OptionalExtension};

const MAX_THINGS: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Thing {
    Document(i64),
    Booking(i64),
    Account(i64),
    Party(i64),
    Order(i64),
    TaxAssignment(i64),
}

impl Thing {
    /// "document:5", for the window.
    pub fn key(self) -> String {
        match self {
            Self::Document(id) => format!("document:{id}"),
            Self::Booking(id) => format!("booking:{id}"),
            Self::Account(id) => format!("account:{id}"),
            Self::Party(id) => format!("party:{id}"),
            Self::Order(id) => format!("order:{id}"),
            Self::TaxAssignment(id) => format!("tax:{id}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub thing: Thing,
    /// "Rechnung", "Buchung", "Konto", "Partner", "Bestellung", "Steuer".
    pub kind: String,
    pub name: String,
    /// ISO day.
    pub day: Option<String>,
    pub cents: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Undo {
    Link(i64),
    Move(i64),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Join {
    pub from: Thing,
    pub to: Thing,
    pub rule: String,
    pub undo: Option<Undo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Joined {
    /// The thing asked first, then the others in the order they were found.
    pub cards: Vec<Card>,
    pub joins: Vec<Join>,
}

/// German, for "Warum?". The rule is taken as the archive stored it, without its version.
pub fn why(rule: &str) -> &'static str {
    match rule.split(':').next().unwrap_or(rule) {
        "link.number" => "Die Rechnungsnummer steht im Verwendungszweck, der Betrag stimmt.",
        "link.party-amount" => "Betrag und Partei stimmen, im Zeitraum der Rechnung.",
        "link.amount-name" => "Der Betrag stimmt, und der Name des Absenders steht in der Buchung.",
        "link.payslip" => "Das Netto der Gehaltsabrechnung kam vom Arbeitgeber in ihrem Monat.",
        "link.owner" => "Du hast diese Buchung zugeordnet.",
        "link.near" => {
            "Die einzige Buchung nahe am Betrag, sie nennt den Absender, und kein anderes Dokument passt zu ihr."
        }
        "link.early" => {
            "Der Betrag stimmt, die Buchung nennt den Absender und liegt bis 14 Tage vor dem Datum."
        }
        "link.authorised" => {
            "Der Beleg hat den Betrag nur autorisiert, das ist die Abbuchung seiner Bestellung."
        }
        "reimbursement" => "Dein Anteil an einer Rechnung, die jemand anderes bezahlt hat.",
        "link.receipt" => "Die Buchung des Zahlungsbelegs gehört auch zu seiner Rechnung.",
        "move.own-iban" => "Die Buchung nennt die IBAN eines eigenen Kontos.",
        "move.marked" => {
            "Die Bank nennt sie eine Umbuchung, die Gegenbuchung steht auf einem eigenen Konto."
        }
        "move.own-name" => {
            "Die Gegenseite trägt deinen Namen, die Gegenbuchung steht am selben Tag auf einem eigenen Konto."
        }
        "move.own-name-alone" => {
            "Die Gegenseite trägt deinen Namen: ein eigenes Konto, das nicht im Archiv ist."
        }
        "move.wallet" => "Eine Auszahlung deines PayPal-Guthabens auf dein Konto.",
        "move.marked-alone" => {
            "Die Bank nennt sie eine Umbuchung, das andere Konto ist nicht im Archiv."
        }
        "move.owner" => "Du hast sie in dieses Konto umgebucht.",
        "move.always" => "Du hast gesagt: an diesen Empfänger künftig immer in dieses Konto.",
        "move.same-day" => {
            "Derselbe Betrag ging am selben Tag von einem eigenen Konto ab und auf einem anderen ein."
        }
        "receipt.owner" => "Du hast den Beleg dieser Rechnung zugeordnet.",
        "receipt.seller-invoice" => {
            "Gleicher Betrag, Datum binnen 10 Tagen, und der Name des Verkäufers oder die Bestellnummer."
        }
        "receipt.same-order" => {
            "Dieselbe Bestellnummer, die Beträge liegen höchstens 1 % oder 1 € auseinander."
        }
        "order.number" => "Die Bestellnummer steht in der Rechnung.",
        "statement" => "Die Buchung steht in diesem Kontoauszug.",
        "account" => "Die Buchung ist auf diesem Konto.",
        "party" => "Der Partner der Buchung oder der Absender des Dokuments.",
        "tax" => "Du hast es für die Steuer zugeordnet.",
        _ => "Eine Regel des Archivs.",
    }
}

fn kind_label(kind: &str) -> &'static str {
    match crate::kinds::Kind::from_code(kind) {
        crate::kinds::Kind::Unknown => "Dokument",
        known => known.label(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Path {
    Goes,
    Ends,
}

struct Walk<'a> {
    conn: &'a Connection,
    cards: BTreeMap<Thing, Card>,
    order: Vec<Thing>,
    joins: Vec<Join>,
    seen_joins: BTreeSet<(Thing, Thing)>,
    queue: VecDeque<Thing>,
}

impl Walk<'_> {
    /// Whether the thing is in the picture now. It is not when the picture is full or the thing is gone, and
    /// either ends the path.
    fn add(&mut self, thing: Thing, path: Path) -> rusqlite::Result<bool> {
        if self.cards.contains_key(&thing) {
            return Ok(true);
        }
        if self.cards.len() >= MAX_THINGS {
            return Ok(false);
        }
        let Some(card) = card(self.conn, thing)? else {
            return Ok(false);
        };
        self.cards.insert(thing, card);
        self.order.push(thing);
        if path == Path::Goes {
            self.queue.push_back(thing);
        }
        Ok(true)
    }

    fn join(&mut self, join: Join, path: Path) -> rusqlite::Result<()> {
        // One end is the thing being followed, the other is new: either may be the `from` of the line.
        if !self.add(join.from, path)? || !self.add(join.to, path)? {
            return Ok(());
        }
        let ends = if join.from <= join.to {
            (join.from, join.to)
        } else {
            (join.to, join.from)
        };
        if self.seen_joins.insert(ends) {
            self.joins.push(join);
        }
        Ok(())
    }

    /// A join that ends its path and cannot be undone.
    fn end(&mut self, from: Thing, to: Thing, rule: &str) -> rusqlite::Result<()> {
        self.join(
            Join {
                from,
                to,
                rule: rule.to_owned(),
                undo: None,
            },
            Path::Ends,
        )
    }

    fn document(&mut self, id: i64) -> rusqlite::Result<()> {
        let me = Thing::Document(id);
        let links: Vec<(i64, i64, String)> = self
            .conn
            .prepare("SELECT id, booking_id, rule FROM links WHERE document_id = ?1 AND undone_at IS NULL ORDER BY id")?
            .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (link, booking, rule) in links {
            self.join(
                Join {
                    from: me,
                    to: Thing::Booking(booking),
                    rule,
                    undo: Some(Undo::Link(link)),
                },
                Path::Goes,
            )?;
        }
        let pairs: Vec<(i64, i64, String)> = self
            .conn
            .prepare("SELECT receipt_id, invoice_id, rule FROM receipts_of WHERE (receipt_id = ?1 OR invoice_id = ?1) AND undone_at IS NULL")?
            .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (receipt, invoice, rule) in pairs {
            let other = if receipt == id { invoice } else { receipt };
            self.join(
                Join {
                    from: me,
                    to: Thing::Document(other),
                    rule,
                    undo: None,
                },
                Path::Goes,
            )?;
        }
        let orders: Vec<i64> = self
            .conn
            .prepare("SELECT id FROM orders WHERE document_id = ?1")?
            .query_map([id], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for order in orders {
            self.end(me, Thing::Order(order), "order.number")?;
        }
        let party: Option<i64> = self
            .conn
            .query_row(
                "SELECT party_id FROM documents WHERE id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        if let Some(party) = party {
            self.end(me, Thing::Party(party), "party")?;
        }
        self.tax("document_id", id, me)
    }

    fn booking(&mut self, id: i64) -> rusqlite::Result<()> {
        let me = Thing::Booking(id);
        let documents: Vec<(i64, i64, String)> = self
            .conn
            .prepare("SELECT id, document_id, rule FROM links WHERE booking_id = ?1 AND undone_at IS NULL ORDER BY id")?
            .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (link, document, rule) in documents {
            self.join(
                Join {
                    from: Thing::Document(document),
                    to: me,
                    rule,
                    undo: Some(Undo::Link(link)),
                },
                Path::Goes,
            )?;
        }
        self.moves(id)?;
        let (account, party, statement): (i64, Option<i64>, Option<i64>) = self.conn.query_row(
            "SELECT b.account_id, b.party_id, s.document_id FROM bookings b LEFT JOIN statements s ON s.id = b.statement_id WHERE b.id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
        )?;
        if let Some(statement) = statement {
            self.end(me, Thing::Document(statement), "statement")?;
        }
        self.end(me, Thing::Account(account), "account")?;
        if let Some(party) = party {
            self.end(me, Thing::Party(party), "party")?;
        }
        self.tax("booking_id", id, me)
    }

    fn moves(&mut self, booking: i64) -> rusqlite::Result<()> {
        let moves: Vec<(i64, i64, Option<i64>, String)> = self
            .conn
            .prepare("SELECT id, out_booking, in_booking, rule FROM booking_pairs WHERE (out_booking = ?1 OR in_booking = ?1) AND undone_at IS NULL")?
            .query_map([booking], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        for (pair, out, into, rule) in moves {
            let other = if out == booking { into } else { Some(out) };
            if let Some(other) = other {
                self.join(
                    Join {
                        from: Thing::Booking(booking),
                        to: Thing::Booking(other),
                        rule,
                        undo: Some(Undo::Move(pair)),
                    },
                    Path::Goes,
                )?;
            }
        }
        Ok(())
    }

    fn tax(&mut self, column: &str, id: i64, me: Thing) -> rusqlite::Result<()> {
        let assignment: Option<i64> = self
            .conn
            .query_row(
                &format!("SELECT id FROM tax_assignments WHERE {column} = ?1"),
                [id],
                |row| row.get(0),
            )
            .optional()?;
        if let Some(assignment) = assignment {
            self.end(me, Thing::TaxAssignment(assignment), "tax")?;
        }
        Ok(())
    }
}

fn card(conn: &Connection, thing: Thing) -> rusqlite::Result<Option<Card>> {
    let card = |kind: &str, name: String, day: Option<String>, cents: Option<i64>| Card {
        thing,
        kind: kind.to_owned(),
        name,
        day,
        cents,
    };
    Ok(match thing {
        Thing::Document(id) => document_card(conn, id)?,
        Thing::Booking(id) => conn
            .query_row(
                "SELECT coalesce(p.name, b.other_side, b.kind), b.day, b.amount_cents FROM bookings b LEFT JOIN parties p ON p.id = b.party_id WHERE b.id = ?1",
                [id],
                |row| Ok(card("Buchung", row.get(0)?, Some(row.get(1)?), Some(row.get(2)?))),
            )
            .optional()?,
        Thing::Account(id) => conn
            .query_row("SELECT name FROM accounts WHERE id = ?1", [id], |row| {
                Ok(card("Konto", row.get(0)?, None, None))
            })
            .optional()?,
        Thing::Party(id) => conn
            .query_row("SELECT name FROM parties WHERE id = ?1", [id], |row| {
                Ok(card("Partner", row.get(0)?, None, None))
            })
            .optional()?,
        Thing::Order(id) => conn
            .query_row(
                "SELECT shop || ' ' || order_number, ordered_at, total_cents FROM orders WHERE id = ?1",
                [id],
                |row| Ok(card("Bestellung", row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?,
        Thing::TaxAssignment(id) => {
            let category: Option<String> = conn
                .query_row("SELECT category FROM tax_assignments WHERE id = ?1", [id], |row| row.get(0))
                .optional()?;
            category.map(|key| {
                let label = crate::taxes::category_of(&key).map_or(key.clone(), |found| found.label.to_owned());
                card("Steuer", label, None, None)
            })
        }
    })
}

fn document_card(conn: &Connection, id: i64) -> rusqlite::Result<Option<Card>> {
    let row: Option<(String, String)> = conn
        .query_row(
            "SELECT coalesce(name, original_name), kind FROM documents WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let Some((name, kind)) = row else {
        return Ok(None);
    };
    let chosen = crate::checks::chosen_of(conn, id)?;
    let value = |field: &str| chosen.get(field).map(|seen| seen.value.clone());
    Ok(Some(Card {
        thing: Thing::Document(id),
        kind: kind_label(&kind).to_owned(),
        name,
        day: value("invoice_date").or_else(|| value("period").map(|month| format!("{month}-01"))),
        cents: value("gross")
            .or_else(|| value("netto"))
            .and_then(|cents| cents.parse().ok()),
    }))
}

/// A thing alone gives one card and no join.
pub fn of(conn: &Connection, start: Thing) -> rusqlite::Result<Joined> {
    let mut walk = Walk {
        conn,
        cards: BTreeMap::new(),
        order: Vec::new(),
        joins: Vec::new(),
        seen_joins: BTreeSet::new(),
        queue: VecDeque::new(),
    };
    if !walk.add(start, Path::Goes)? {
        return Ok(Joined::default());
    }
    while let Some(thing) = walk.queue.pop_front() {
        match thing {
            Thing::Document(id) => walk.document(id)?,
            Thing::Booking(id) => walk.booking(id)?,
            _ => {}
        }
    }
    let Walk {
        mut cards,
        order,
        joins,
        ..
    } = walk;
    Ok(Joined {
        cards: order
            .into_iter()
            .filter_map(|thing| cards.remove(&thing))
            .collect(),
        joins,
    })
}

#[cfg(test)]
mod tests;
