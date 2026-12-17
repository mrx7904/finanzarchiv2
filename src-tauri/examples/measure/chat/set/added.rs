//! The questions the lookups of a later day answer: the change in percent, the largest of a year, what the archive
//! keeps beside the money (the moves between own accounts, a depot, the savings hints), and an invoice's number and
//! who paid it. Each is made only where the archive holds its truth, which the core reads.

use finanzarchiv2_lib::bookings::{Filter, page};
use finanzarchiv2_lib::directions::BookingDirection;
use finanzarchiv2_lib::evaluations::Side;
use finanzarchiv2_lib::invoices::{self, Payment};
use finanzarchiv2_lib::{checks, depot, hints};
use jiff::civil::Date;
use rusqlite::Connection;

use super::{
    BALANCES, Facts, Kind, OF_COMPARISON, OF_DOCUMENT, OF_HINTS, OF_LARGEST, OF_MOVES, Question,
    question,
};
use crate::chat::judge::Expected;

/// The change of the spending from the year before in whole per cent, rounded as the judge rounds a share.
pub(super) fn change_in_percent(facts: &Facts) -> Vec<Question> {
    let Some(before) = &facts.before else {
        return Vec::new();
    };
    let earlier = before.total(Side::Spending).cents;
    if earlier <= 0 {
        return Vec::new();
    }
    let change = facts.spent() - earlier;
    if change == 0 {
        return Vec::new();
    }
    let half = if change < 0 {
        -earlier / 2
    } else {
        earlier / 2
    };
    vec![
        question(
            "vergleich.prozent",
            Kind::Comparison,
            format!(
                "Um wie viel Prozent haben sich meine Ausgaben von {} auf {} verändert?",
                facts.year - 1,
                facts.year
            ),
            Expected::Changed {
                by: Box::new(Expected::Share(((change * 100 + half) / earlier).abs())),
                up: change > 0,
            },
        )
        .needing(&[OF_COMPARISON]),
    ]
}

/// The bookings of `filter` in `year`, as "Umsätze" lists them.
fn listed(
    conn: &Connection,
    year: i32,
    direction: BookingDirection,
) -> rusqlite::Result<Vec<page::Listed>> {
    let filter = Filter {
        from: Some(format!("{year:04}-01-01")),
        to: Some(format!("{year:04}-12-31")),
        direction: Some(direction),
        ..Filter::default()
    };
    page::listed(conn, &filter, u32::MAX, 0)
}

pub(super) fn largest(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let year = facts.year;
    let mut made = Vec::new();
    let mut spent: Vec<i64> = listed(conn, year, BookingDirection::Out)?
        .into_iter()
        .map(|booking| booking.cents)
        .filter(|cents| *cents < 0)
        .collect();
    spent.sort_unstable();
    // The largest only where no other booking is as large, so the question has one answer.
    if let [first, second, ..] = spent.as_slice()
        && first != second
    {
        made.push(
            question(
                "groesste.buchung",
                Kind::Largest,
                format!("Was war {year} meine größte einzelne Ausgabe?"),
                Expected::amounts(vec![*first]),
            )
            .needing(&[OF_LARGEST]),
        );
    }
    if let [first, second, ..] = facts.parties.as_slice()
        && first.sum.cents != second.sum.cents
    {
        made.push(
            question(
                "groesste.partei",
                Kind::Largest,
                format!("An welchen Zahlungspartner ging {year} das meiste Geld, und wie viel?"),
                Expected::amounts(vec![first.sum.cents]),
            )
            .needing(&[OF_LARGEST]),
        );
    }
    if let [first, second, third, ..] = facts.categories.as_slice() {
        made.push(
            question(
                "groesste.drei_kategorien",
                Kind::Largest,
                format!("Welche drei Kategorien hatten {year} die höchsten Ausgaben, mit Betrag?"),
                Expected::amounts(vec![first.sum.cents, second.sum.cents, third.sum.cents]),
            )
            .needing(&[OF_LARGEST]),
        );
    }
    Ok(made)
}

pub(super) fn held(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let year = facts.year;
    let mut made = Vec::new();
    let moved: Vec<i64> = listed(conn, year, BookingDirection::Moves)?
        .into_iter()
        .map(|half| half.cents)
        .filter(|cents| *cents < 0)
        .collect();
    if !moved.is_empty() {
        made.push(
            question(
                "archiv.umbuchungen",
                Kind::Held,
                format!("Wie viel Geld habe ich {year} insgesamt zwischen meinen eigenen Konten umgebucht?"),
                Expected::amounts(vec![moved.iter().sum()]),
            )
            .needing(&[OF_MOVES]),
        );
    }
    if let Some(worth) = depot_worth(conn, facts.today)? {
        made.push(
            question(
                "archiv.depot",
                Kind::Held,
                "Was ist mein Depot laut der letzten Eingabe wert?".into(),
                Expected::amounts(vec![worth]),
            )
            .needing(&[&[BALANCES]]),
        );
    }
    if let Some(hint) = hints::found(conn, facts.today)?.first() {
        made.push(
            question(
                "archiv.sparhinweis",
                Kind::Held,
                "Welche Sparhinweise hat das Archiv für mich? Nenne den ersten mit seinem Betrag."
                    .into(),
                Expected::amounts(vec![hint.cents]),
            )
            .needing(&[OF_HINTS]),
        );
    }
    Ok(made)
}

/// The last value of the one depot of the archive, none where there is no depot or more than one.
fn depot_worth(conn: &Connection, today: Date) -> rusqlite::Result<Option<i64>> {
    let depots: Vec<i64> = conn
        .prepare("SELECT id FROM accounts WHERE kind = 'depot'")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let [only] = depots.as_slice() else {
        return Ok(None);
    };
    Ok(depot::of(conn, *only, today)?
        .and_then(|held| held.value)
        .map(|value| value.worth.value()))
}

/// An invoice's number, and who paid an invoice for the owner, each of a sender with one invoice alone.
pub(super) fn documents(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Question>> {
    let payments = invoices::payments(conn, today)?;
    let mut numbered: Option<(String, String)> = None;
    let mut paid_by: Option<(String, String)> = None;
    for (id, sender) in super::named::senders_alone(conn)? {
        let chosen = checks::chosen_of(conn, id)?;
        if numbered.is_none()
            && let Some(number) = chosen.get("invoice_number")
        {
            numbered = Some((sender.clone(), number.value.clone()));
        }
        if paid_by.is_none()
            && let Some(Payment::PaidBy { name, .. }) = payments.get(&id)
        {
            paid_by = Some((sender, name.clone()));
        }
    }
    let mut made = Vec::new();
    if let Some((sender, number)) = numbered {
        made.push(
            question(
                "dokument.rechnungsnummer",
                Kind::Document,
                format!("Welche Rechnungsnummer hat die Rechnung von {sender}?"),
                Expected::Words {
                    right: vec![number],
                    others: Vec::new(),
                },
            )
            .needing(&[OF_DOCUMENT]),
        );
    }
    if let Some((sender, name)) = paid_by {
        made.push(
            question(
                "dokument.bezahlt_von",
                Kind::Document,
                format!("Wer hat die Rechnung von {sender} bezahlt?"),
                Expected::Words {
                    right: vec![name],
                    others: Vec::new(),
                },
            )
            .needing(&[OF_DOCUMENT]),
        );
    }
    Ok(made)
}
