//! The statements of one invented account: the odd months in layout A, the table of the owner's bank
//! (knowledge/decision-statements.md), the even months in a layout no reader knows, which must wait. Layout A and the
//! truth beside it also serve the chat corpus.

use jiff::civil::{Date, date};
use serde_json::{Value, json};

use crate::pdf::{Text, bytes, pages_pdf, text};
use crate::{BANK, EMPLOYER, Rng, SENDERS, Writer, iban, printed, printed_day};

const STATEMENTS: i8 = 6;
const BOOKINGS_PER_PAGE: usize = 8;

/// The kinds of booking a statement of layout A prints, `true` for money in.
const BOOKING_KINDS: [(&str, bool); 5] = [
    ("Basislastschrift", false),
    ("Kartenzahlung girocard", false),
    ("Überweisungsauftrag", false),
    ("Dauerauftragsbelast", false),
    ("Lohn/Gehalt", true),
];

#[derive(Clone)]
pub struct Booking {
    pub on: Date,
    pub party: &'static str,
    /// Negative for money out.
    pub amount: i64,
    pub kind: &'static str,
    pub purpose: String,
}

pub struct Statement<'a> {
    pub account: &'a str,
    /// The number within its year, which is the year of `from`.
    pub number: i8,
    pub from: Date,
    /// The last day of the month before, the day the old balance stands on.
    pub before: Date,
    pub to: Date,
    pub opening: i64,
    pub closing: i64,
    pub bookings: &'a [Booking],
}

pub fn write_statements(rng: &mut Rng, writer: &Writer) {
    let account = iban(rng);
    let mut balance = rng.cents(50_000, 500_000);
    for number in 1..=STATEMENTS {
        let opening = balance;
        let from = date(2026, number, 1);
        let before = from.yesterday().unwrap_or(from);
        let bookings = draw_bookings(rng, number, before);
        balance = opening + bookings.iter().map(|booking| booking.amount).sum::<i64>();
        let statement = Statement {
            account: &account,
            number,
            from,
            before,
            to: from.last_of_month(),
            opening,
            closing: balance,
            bookings: &bookings,
        };
        let layout_a = number % 2 == 1;
        let pages = if layout_a {
            layout_a_pages(&statement)
        } else {
            vec![unknown_layout(&statement)]
        };
        let truth = truth_of(&statement, layout_a);
        writer.write(
            "kontoauszuege",
            &format!("kontoauszug-2026-{number:02}"),
            &bytes(pages_pdf(&pages)),
            truth,
        );
    }
}

/// What a statement holds as printed. Layout A begins its period on the day of the old balance, the unknown layout
/// prints "Zeitraum" from the first.
pub fn truth_of(statement: &Statement, layout_a: bool) -> Value {
    let period_from = if layout_a {
        statement.before
    } else {
        statement.from
    };
    json!({
        "kind": "statement",
        "text_layer": true,
        "layout": if layout_a { json!("A") } else { json!(null) },
        "fields": {
            "iban": statement.account, "period_from": printed_day(period_from), "period_to": printed_day(statement.to),
            "opening": printed(statement.opening), "closing": printed(statement.closing),
        },
        "bookings": statement.bookings.iter().map(|booking| json!({
            "date": printed_day(booking.on), "party": booking.party, "kind": booking.kind, "printed": printed(booking.amount.abs()), "cents": booking.amount,
        })).collect::<Vec<_>>(),
        "cents": { "opening": statement.opening, "closing": statement.closing },
    })
}

/// The bookings of a month in the order of their days. January carries one of the last day of December, whose year
/// comes from the period.
fn draw_bookings(rng: &mut Rng, number: i8, before: Date) -> Vec<Booking> {
    let mut bookings = Vec::new();
    if number == 1 {
        bookings.push(Booking {
            on: before,
            party: "Testhaus Energie AG",
            amount: -rng.cents(500, 20_000),
            kind: "Basislastschrift",
            purpose: String::new(),
        });
    }
    for _ in 0..(4 + rng.below(14)) {
        let on = date(2026, number, i8::try_from(1 + rng.below(28)).unwrap_or(1));
        let (kind, income) = BOOKING_KINDS[usize::try_from(rng.below(5)).unwrap_or(0)];
        let amount = if income {
            rng.cents(10_000, 400_000)
        } else {
            -rng.cents(500, 90_000)
        };
        let party = if income {
            EMPLOYER
        } else {
            SENDERS[usize::try_from(rng.below(10)).unwrap_or(0)]
        };
        bookings.push(Booking {
            on,
            party,
            amount,
            kind,
            purpose: String::new(),
        });
    }
    bookings.sort_by_key(|booking| booking.on);
    for booking in &mut bookings {
        booking.purpose = rng_free_purpose(booking.amount);
    }
    bookings
}

/// "1.234,56 H" for money in, "1.234,56 S" for money out, as layout A prints a balance or booking.
fn soll_haben(cents: i64) -> String {
    format!(
        "{} {}",
        printed(cents.abs()),
        if cents < 0 { "S" } else { "H" }
    )
}

/// Layout A: the old balance, the bookings eight to a page, carried over between pages, the new balance.
pub fn layout_a_pages(statement: &Statement) -> Vec<Vec<Text>> {
    let chunks: Vec<&[Booking]> = statement.bookings.chunks(BOOKINGS_PER_PAGE).collect();
    let pages = chunks.len().max(1);
    let mut carried = statement.opening;
    let mut out = Vec::new();
    for (index, chunk) in chunks.iter().enumerate() {
        let mut texts = layout_a_head(statement, index + 1, pages);
        let mut y = 684;
        texts.push(carried_in(statement, index, carried, y));
        y -= 18;
        for booking in *chunk {
            booking_lines(&mut texts, booking, y);
            y -= 40;
            carried += booking.amount;
        }
        let next_page = (index + 1 < pages).then_some(index + 2);
        texts.push(carried_out(statement, next_page, carried, y));
        // The codes of the form at the left edge are no part of the table.
        texts.push(text(2, 60, 6, "9999"));
        out.push(texts);
    }
    out
}

fn layout_a_head(statement: &Statement, page: usize, pages: usize) -> Vec<Text> {
    vec![
        text(125, 800, 9, format!("{BANK} eG")),
        text(126, 788, 8, "Beispielweg 1, 12345 Musterstadt"),
        text(
            336,
            770,
            9,
            format!(
                "Kontoauszug Nr. {}/{}",
                statement.number,
                statement.from.year()
            ),
        ),
        text(
            335,
            758,
            8,
            format!(
                "erstellt am {} 08:00 Blatt {page} von {pages}",
                printed_day(statement.to)
            ),
        ),
        text(
            336,
            746,
            8,
            format!("IBAN: {} BIC: MUSTDEXXXXX", statement.account),
        ),
        text(40, 700, 8, "Bu-Tag Wert Vorgang"),
    ]
}

/// The old balance on the first page, what is carried over on the others.
fn carried_in(statement: &Statement, index: usize, carried: i64, y: i64) -> Text {
    if index == 0 {
        text(
            234,
            y,
            9,
            format!(
                "alter Kontostand vom {} {}",
                printed_day(statement.before),
                soll_haben(statement.opening)
            ),
        )
    } else {
        text(
            278,
            y,
            9,
            format!("Übertrag von Blatt {index} {}", soll_haben(carried)),
        )
    }
}

/// What is carried to `next_page`, the new balance on the last page.
fn carried_out(statement: &Statement, next_page: Option<usize>, carried: i64, y: i64) -> Text {
    match next_page {
        Some(next) => text(
            278,
            y,
            9,
            format!("Übertrag auf Blatt {next} {}", soll_haben(carried)),
        ),
        None => text(
            234,
            y,
            9,
            format!(
                "neuer Kontostand vom {} {}",
                printed_day(statement.to),
                soll_haben(statement.closing)
            ),
        ),
    }
}

fn booking_lines(texts: &mut Vec<Text>, booking: &Booking, y: i64) {
    let short = booking.on.strftime("%d.%m.").to_string();
    texts.push(text(40, y, 9, format!("{short} {short} {}", booking.kind)));
    texts.push(text(470, y, 9, soll_haben(booking.amount)));
    texts.push(text(116, y - 11, 8, booking.party.to_string()));
    texts.push(text(
        116,
        y - 22,
        8,
        format!("Verwendungszweck {}", booking.purpose),
    ));
}

/// A purpose that follows from the amount, so the corpus stays the same for a seed.
fn rng_free_purpose(amount: i64) -> String {
    format!("Vertrag {:06}", amount.unsigned_abs() % 1_000_000)
}

/// A layout no reader knows: sums with a sign, no table head.
fn unknown_layout(statement: &Statement) -> Vec<Text> {
    let mut texts = vec![
        text(60, 780, 14, BANK),
        text(
            60,
            756,
            12,
            format!("Umsatzübersicht {}/2026", statement.number),
        ),
        text(60, 738, 10, format!("IBAN {}", statement.account)),
        text(
            60,
            722,
            10,
            format!(
                "Zeitraum {} bis {}",
                printed_day(statement.from),
                printed_day(statement.to)
            ),
        ),
        text(60, 700, 10, "Saldo alt"),
        text(420, 700, 10, printed(statement.opening)),
    ];
    for (index, booking) in statement.bookings.iter().enumerate() {
        let y = 670 - 18 * i64::try_from(index).unwrap_or(0);
        texts.push(text(60, y, 9, booking.party.to_string()));
        texts.push(text(300, y, 9, printed_day(booking.on)));
        texts.push(text(420, y, 9, printed(booking.amount)));
    }
    let last = 670 - 18 * i64::try_from(statement.bookings.len()).unwrap_or(0) - 10;
    texts.push(text(60, last, 10, "Saldo neu"));
    texts.push(text(420, last, 10, printed(statement.closing)));
    texts
}
