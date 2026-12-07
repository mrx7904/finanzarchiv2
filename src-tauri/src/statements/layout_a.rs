//! Layout A: a table with the column heads "Bu-Tag Wert Vorgang". A booking starts with its day
//! and its day of value ("dd.mm." each), the kind beside them and the amount at the right with
//! S (money out) or H (money in). The lines below it, indented, are the other side and the purpose.
//! "alter Kontostand vom" and "neuer Kontostand vom" frame the table, "Übertrag auf/von Blatt"
//! carries it from page to page. Named by its layout, never by a bank (decision-public-repository.md).

use std::sync::LazyLock;

use jiff::civil::Date;
use regex::Regex;

use super::{Booking, Statement};
use crate::fixed::pattern;
use crate::money::Cents;
use crate::readers::Line;

const NAME: &str = "A";

/// An amount as the layout prints it, and after it S for money out or H for money in.
const AMOUNT_AND_SIDE: &str = r"((?:\d{1,3}(?:\.\d{3})+|\d+),\d{2})\s+([SH])";

static BOOKING: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        &[
            r"^(\d{2})\.(\d{2})\.\s+(\d{2})\.(\d{2})\.\s+(.*?)\s*",
            AMOUNT_AND_SIDE,
            "$",
        ]
        .concat(),
    )
});
static BALANCE: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        &[
            r"(alter|neuer) Kontostand(?: vom (\d{2})\.(\d{2})\.(\d{4}))?\s+",
            AMOUNT_AND_SIDE,
        ]
        .concat(),
    )
});
static CARRY: LazyLock<Regex> = LazyLock::new(|| pattern(r"^Übertrag (auf|von) Blatt \d+"));
static NUMBER: LazyLock<Regex> = LazyLock::new(|| pattern(r"Kontoauszug Nr\.\s*(\d+/\d{4})"));
static IBAN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"IBAN:?\s*([A-Z]{2}\d{2}(?:\s?[A-Z0-9]{4}){3,7}(?:\s?[A-Z0-9]{1,3})?)")
});

/// The table's columns start at the left of the page, in PDF points. The codes of the form at its
/// very edge do not.
const TABLE_LEFT: f64 = 30.0;
/// The lines of the other side and the purpose are indented under the kind, in PDF points.
const INDENT: f64 = 90.0;

/// Reads a statement of layout A. `None` when the lines are not one, or a part is missing.
pub fn read(lines: &[Line]) -> Option<Statement> {
    if !recognizes(lines) {
        return None;
    }
    let balances = Balances::read(lines)?;
    let iban = lines.iter().find_map(|line| {
        IBAN.captures(&line.text)
            .map(|found| found[1].replace(' ', ""))
    })?;
    let number = lines
        .iter()
        .find_map(|line| NUMBER.captures(&line.text).map(|found| found[1].to_owned()));
    let bank = lines
        .iter()
        .find(|line| line.page == 1)
        .map(|line| crate::readers::name::clean(&line.text));
    let mut table = Table::closing_on(balances.closing_day);
    for line in lines {
        table.take(line)?;
    }
    // Without its day, the old balance holds up to the day before the first booking.
    let opening_day = match balances.opening_day {
        Some(printed) => printed,
        None => table
            .bookings
            .first()
            .map_or(balances.closing_day, |booking| booking.day)
            .yesterday()
            .ok()?,
    };
    Some(Statement {
        layout: NAME,
        bank,
        iban,
        number,
        opening_day,
        closing_day: balances.closing_day,
        opening: balances.opening,
        closing: balances.closing,
        bookings: table.bookings,
    })
}

/// Whether the lines are a statement of layout A: the column heads and both balances.
fn recognizes(lines: &[Line]) -> bool {
    lines
        .iter()
        .any(|line| line.text.contains("Bu-Tag") && line.text.contains("Vorgang"))
        && lines
            .iter()
            .any(|line| line.text.contains("alter Kontostand"))
        && lines
            .iter()
            .any(|line| line.text.contains("neuer Kontostand vom"))
}

/// The two balances that frame the table.
struct Balances {
    /// None on the first statement of a new account, which prints its old balance without a day.
    opening_day: Option<Date>,
    opening: Cents,
    closing_day: Date,
    closing: Cents,
}

impl Balances {
    /// The first old balance and the last new one. `None` when one is missing or cannot be read.
    fn read(lines: &[Line]) -> Option<Self> {
        let mut opening = None;
        let mut closing = None;
        for line in lines {
            let Some(found) = BALANCE.captures(&line.text) else {
                continue;
            };
            let on = match (found.get(2), found.get(3), found.get(4)) {
                (Some(day), Some(month), Some(year)) => {
                    Some(full_day(day.as_str(), month.as_str(), year.as_str())?)
                }
                _ => None,
            };
            let amount = signed(&found[5], &found[6])?;
            if &found[1] == "alter" {
                opening = opening.or(Some((on, amount)));
            } else {
                closing = Some((on?, amount));
            }
        }
        let (opening_day, opening) = opening?;
        let (closing_day, closing) = closing?;
        Some(Self {
            opening_day,
            opening,
            closing_day,
            closing,
        })
    }
}

/// The table as it is walked line by line, over the pages.
struct Table {
    closing_day: Date,
    bookings: Vec<Booking>,
    /// Between the column heads of a page and the carry to the next, or the new balance.
    inside: bool,
    /// After the new balance nothing is a booking.
    ended: bool,
    page: Option<u32>,
}

impl Table {
    fn closing_on(closing_day: Date) -> Self {
        Self {
            closing_day,
            bookings: Vec::new(),
            inside: false,
            ended: false,
            page: None,
        }
    }

    /// `None` when a line begins a booking that cannot be read: the statement is none then, as
    /// its balance could not prove it.
    fn take(&mut self, line: &Line) -> Option<()> {
        if self.page != Some(line.page) {
            self.page = Some(line.page);
            self.inside = false;
        }
        let text = line.text.trim();
        if self.ended || line.left < TABLE_LEFT {
            return Some(());
        }
        if text.starts_with("Bu-Tag") {
            self.inside = true;
            return Some(());
        }
        if !self.inside {
            return Some(());
        }
        if text.contains("neuer Kontostand vom") {
            self.ended = true;
        } else if CARRY.is_match(text) {
            self.inside = !text.starts_with("Übertrag auf");
        } else if !text.contains("alter Kontostand") {
            self.take_row(line, text)?;
        }
        Some(())
    }

    /// A line that begins a booking, or one under a booking: the first is the other side, the
    /// rest the purpose.
    fn take_row(&mut self, line: &Line, text: &str) -> Option<()> {
        if let Some(found) = BOOKING.captures(text) {
            let on = in_year(&found[1], &found[2], self.closing_day)?;
            self.bookings.push(Booking {
                day: on,
                value_day: value_day(&found[3], &found[4], on),
                amount: signed(&found[6], &found[7])?,
                kind: found[5].trim().to_owned(),
                other_side: None,
                purpose: String::new(),
                line: line.clone(),
            });
        } else if let Some(booking) = self.bookings.last_mut().filter(|_| line.left >= INDENT) {
            match &booking.other_side {
                None => booking.other_side = Some(text.to_owned()),
                Some(_) if booking.purpose.is_empty() => booking.purpose = text.to_owned(),
                Some(_) => {
                    booking.purpose.push(' ');
                    booking.purpose.push_str(text);
                }
            }
        }
        Some(())
    }
}

fn signed(printed: &str, side: &str) -> Option<Cents> {
    let cents = Cents::parse_de(printed).ok()?;
    Some(if side == "S" {
        Cents::new(-cents.value())
    } else {
        cents
    })
}

fn full_day(day: &str, month: &str, year: &str) -> Option<Date> {
    Date::new(year.parse().ok()?, month.parse().ok()?, day.parse().ok()?).ok()
}

/// The year of a "dd.mm." in a statement that closes on `closing`: a month after the closing month
/// is of the year before (a December booking in a January statement).
fn in_year(day_text: &str, month_text: &str, closing: Date) -> Option<Date> {
    let month: i8 = month_text.parse().ok()?;
    let year = if month > closing.month() {
        closing.year() - 1
    } else {
        closing.year()
    };
    Date::new(year, month, day_text.parse().ok()?).ok()
}

/// The day of value of a booking: the year of its day, a year on or back where that is nearer. A booking of
/// 30.12. whose value is 02.01. is valued in the next year, which `in_year` never gives.
fn value_day(day_text: &str, month_text: &str, on: Date) -> Option<Date> {
    let day_of_month: i8 = day_text.parse().ok()?;
    let month: i8 = month_text.parse().ok()?;
    [on.year(), on.year() + 1, on.year() - 1]
        .into_iter()
        .filter_map(|year| Date::new(year, month, day_of_month).ok())
        .min_by_key(|candidate| (*candidate - on).get_days().abs())
}

#[cfg(test)]
mod value_day_tests {
    use super::*;

    #[test]
    fn a_value_day_in_january_of_a_december_booking_is_of_the_next_year() {
        let on = jiff::civil::date(2026, 12, 30);
        assert_eq!(
            value_day("02", "01", on),
            Some(jiff::civil::date(2027, 1, 2))
        );
        assert_eq!(value_day("30", "12", on), Some(on));
        let early = jiff::civil::date(2027, 1, 2);
        assert_eq!(
            value_day("31", "12", early),
            Some(jiff::civil::date(2026, 12, 31))
        );
    }
}
