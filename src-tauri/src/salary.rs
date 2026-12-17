//! Salary from the payslips: Brutto, Netto and the deductions of every month and year from the
//! filed payslips, each value the one that counts (`checks::chosen`). A month within the range of
//! the payslips without one is missing, never zero, and the Netto stands against the booking that
//! paid it (knowledge/decision-salary.md).

use std::collections::BTreeMap;

use jiff::civil::Date;
use rusqlite::{Connection, params};

use crate::checks;

/// An amount of a payslip the window shows. Read from the field of the archive named by its code, and sent to the
/// window as that code: `serde` writes each case in lower case, which is the code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum PayslipField {
    Brutto,
    Netto,
    Lohnsteuer,
    Solidaritaetszuschlag,
    Kirchensteuer,
    Krankenversicherung,
    Rentenversicherung,
    Arbeitslosenversicherung,
    Pflegeversicherung,
}

impl PayslipField {
    /// The amounts of a payslip, in the order the window shows them.
    pub const ALL: [Self; 9] = [
        Self::Brutto,
        Self::Netto,
        Self::Lohnsteuer,
        Self::Solidaritaetszuschlag,
        Self::Kirchensteuer,
        Self::Krankenversicherung,
        Self::Rentenversicherung,
        Self::Arbeitslosenversicherung,
        Self::Pflegeversicherung,
    ];

    /// The German name of the amount.
    pub fn label(self) -> &'static str {
        match self {
            Self::Brutto => "Brutto",
            Self::Netto => "Netto",
            Self::Lohnsteuer => "Lohnsteuer",
            Self::Solidaritaetszuschlag => "Solidaritätszuschlag",
            Self::Kirchensteuer => "Kirchensteuer",
            Self::Krankenversicherung => "Krankenversicherung",
            Self::Rentenversicherung => "Rentenversicherung",
            Self::Arbeitslosenversicherung => "Arbeitslosenversicherung",
            Self::Pflegeversicherung => "Pflegeversicherung",
        }
    }

    /// The name of the field in the archive.
    pub fn code(self) -> &'static str {
        match self {
            Self::Brutto => "brutto",
            Self::Netto => "netto",
            Self::Lohnsteuer => "lohnsteuer",
            Self::Solidaritaetszuschlag => "solidaritaetszuschlag",
            Self::Kirchensteuer => "kirchensteuer",
            Self::Krankenversicherung => "krankenversicherung",
            Self::Rentenversicherung => "rentenversicherung",
            Self::Arbeitslosenversicherung => "arbeitslosenversicherung",
            Self::Pflegeversicherung => "pflegeversicherung",
        }
    }
}

/// What a payslip paid out, kept beside the amounts the window shows.
const PAID_OUT: &str = "auszahlung";
const NETTO: &str = "netto";
/// What the employer gave back with the pay, such as the fees of a course, kept beside the amounts the window shows.
pub const REFUND: &str = "erstattung";
/// The month of a payslip, `YYYY-MM` as the reader stores it.
const PERIOD: &str = "period";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Month {
    pub year: i32,
    /// 1 is January.
    pub month: i8,
    /// The payslips of the month, two when there were two employers.
    pub payslips: Vec<i64>,
    /// The amounts by field, summed over the payslips; a field no payslip has is absent.
    pub amounts: BTreeMap<&'static str, i64>,
    /// What the payslips paid out, each its payout, else its Netto. The fields summed first give
    /// a false difference where one of two payslips prints no payout.
    pub expected: Option<i64>,
    /// What the bookings linked to the payslips brought.
    pub paid: Option<i64>,
    /// Those bookings, each once, the oldest first.
    pub bookings: Vec<i64>,
}

impl Month {
    /// No payslip: "fehlt".
    pub fn is_missing(&self) -> bool {
        self.payslips.is_empty()
    }

    /// What the bookings brought minus what was paid out, else the Netto, when both are known and
    /// they differ. A deduction or a refund after the Netto is no difference.
    pub fn difference(&self) -> Option<i64> {
        let expected = self.expected?;
        let paid = self.paid?;
        (paid != expected).then_some(paid - expected)
    }
}

/// A year of the range: its months from the first payslip's to the last's, and the sums.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Year {
    pub year: i32,
    pub months: Vec<Month>,
    pub totals: BTreeMap<&'static str, i64>,
}

impl Year {
    pub fn missing(&self) -> usize {
        self.months
            .iter()
            .filter(|month| month.is_missing())
            .count()
    }
}

/// The months of the range within a period, and their sums.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeriodMonths {
    pub months: Vec<Month>,
    pub totals: BTreeMap<&'static str, i64>,
    /// The filed payslips whose month cannot be read: they stand in no month, so they are told beside every period that
    /// has one.
    pub without_month: Vec<i64>,
}

/// Every month from the first payslip's to the last's, the missing ones included.
pub fn months(conn: &Connection) -> rusqlite::Result<Vec<Month>> {
    Ok(filed(conn)?.months)
}

/// The years of the range, newest first, each with its months and sums.
pub fn years(conn: &Connection) -> rusqlite::Result<Vec<Year>> {
    let mut by_year: BTreeMap<i32, Vec<Month>> = BTreeMap::new();
    for month in months(conn)? {
        by_year.entry(month.year).or_default().push(month);
    }
    Ok(by_year
        .into_iter()
        .rev()
        .map(|(year, months)| Year {
            year,
            totals: totals(&months),
            months,
        })
        .collect())
}

/// The months of the range within a period of "Auswertungen", oldest first, and their sums; None when the period
/// holds no month of the range.
pub fn of_period(
    conn: &Connection,
    period: crate::evaluations::Period,
) -> rusqlite::Result<Option<PeriodMonths>> {
    let Filed {
        months,
        without_month,
    } = filed(conn)?;
    let within: Vec<Month> = months
        .into_iter()
        .filter(|month| {
            // A year the calendar does not hold is in no period.
            i16::try_from(month.year)
                .ok()
                .and_then(|year| Date::new(year, month.month, 1).ok())
                .is_some_and(|first| period.month_of(first).is_some())
        })
        .collect();
    if within.is_empty() {
        return Ok(None);
    }
    Ok(Some(PeriodMonths {
        totals: totals(&within),
        months: within,
        without_month,
    }))
}

/// The filed payslips by month, and those whose month cannot be read.
struct Filed {
    months: Vec<Month>,
    without_month: Vec<i64>,
}

fn filed(conn: &Connection) -> rusqlite::Result<Filed> {
    let mut by_month: BTreeMap<(i32, i8), Month> = BTreeMap::new();
    let mut without_month = Vec::new();
    for payslip in filed_payslips(conn)? {
        let chosen = checks::chosen_of(conn, payslip)?;
        let Some((year, month)) = chosen.get(PERIOD).and_then(|seen| month_of(&seen.value)) else {
            without_month.push(payslip);
            continue;
        };
        let of_month = by_month.entry((year, month)).or_insert_with(|| Month {
            year,
            month,
            ..Month::default()
        });
        of_month.add_payslip(payslip, &chosen);
        of_month.add_paid(conn, payslip)?;
    }
    for month in by_month.values_mut() {
        month.bookings = bookings_of(conn, &month.payslips)?;
    }
    Ok(Filed {
        months: with_the_months_between(by_month),
        without_month,
    })
}

/// The bookings linked to some payslips, each once, the oldest first.
fn bookings_of(conn: &Connection, payslips: &[i64]) -> rusqlite::Result<Vec<i64>> {
    // A list of numbers is always written. Were it not, no booking would be asked for.
    let ids = serde_json::to_string(payslips).unwrap_or_else(|_| "[]".into());
    conn.prepare(
        "SELECT b.id FROM bookings b
         WHERE b.id IN (SELECT l.booking_id FROM links l WHERE l.undone_at IS NULL AND l.document_id IN (SELECT value FROM json_each(?1)))
         ORDER BY b.day, b.id",
    )?
    .query_map([ids], |row| row.get(0))?
    .collect()
}

fn filed_payslips(conn: &Connection) -> rusqlite::Result<Vec<i64>> {
    conn.prepare("SELECT id FROM documents WHERE state = 'filed' AND kind = 'payslip' ORDER BY id")?
        .query_map([], |row| row.get(0))?
        .collect()
}

fn month_of(period: &str) -> Option<(i32, i8)> {
    let day: Date = format!("{period}-01").parse().ok()?;
    Some((day.year().into(), day.month()))
}

impl Month {
    fn add_payslip(&mut self, payslip: i64, chosen: &BTreeMap<String, checks::Seen>) {
        // An amount that is no number of cents is an amount the payslip does not have.
        let cents_of = |field: &str| {
            chosen
                .get(field)
                .and_then(|seen| seen.value.parse::<i64>().ok())
        };
        self.payslips.push(payslip);
        if let Some(out) = cents_of(PAID_OUT).or_else(|| cents_of(NETTO)) {
            self.expected = Some(self.expected.unwrap_or(0) + out);
        }
        for field in PayslipField::ALL
            .iter()
            .map(|field| field.code())
            .chain([PAID_OUT, REFUND])
        {
            if let Some(cents) = cents_of(field) {
                *self.amounts.entry(field).or_default() += cents;
            }
        }
    }

    fn add_paid(&mut self, conn: &Connection, payslip: i64) -> rusqlite::Result<()> {
        let paid: Option<i64> = conn.query_row(
            "SELECT sum(cents) FROM links WHERE document_id = ?1 AND undone_at IS NULL",
            params![payslip],
            |row| row.get(0),
        )?;
        if let Some(paid) = paid {
            *self.paid.get_or_insert(0) += paid;
        }
        Ok(())
    }
}

fn with_the_months_between(mut by_month: BTreeMap<(i32, i8), Month>) -> Vec<Month> {
    let (Some(&first), Some(&last)) = (by_month.keys().next(), by_month.keys().next_back()) else {
        return Vec::new();
    };
    let mut all = Vec::new();
    let (mut year, mut month) = first;
    while (year, month) <= last {
        all.push(by_month.remove(&(year, month)).unwrap_or(Month {
            year,
            month,
            ..Month::default()
        }));
        (year, month) = if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        };
    }
    all
}

fn totals(months: &[Month]) -> BTreeMap<&'static str, i64> {
    let mut by_field: BTreeMap<&'static str, i64> = BTreeMap::new();
    for month in months {
        for (field, cents) in &month.amounts {
            *by_field.entry(field).or_default() += cents;
        }
    }
    by_field
}

#[cfg(test)]
mod tests;
