//! The questions an owner asks of a household's archive beyond one year or one month and beyond the words of a
//! party: a quarter, the months across the turn of a year, everything since a month, how often and when last, what
//! runs every month, what is still to pay, what the tax return collects, the largest money in, the money on all
//! accounts at the end of a month, two parties whose names begin alike, and a month without a category. Each is asked
//! in an owner's words, never in those of a tool, its value computed by the core and left out where the archive does
//! not hold its truth.

use finanzarchiv2_lib::bookings::{Filter, page};
use finanzarchiv2_lib::directions::BookingDirection;
use finanzarchiv2_lib::evaluations::{self, Period, Side, Totals};
use finanzarchiv2_lib::{balances, checks, days, invoices, recurring, taxes};
use jiff::civil::{Date, date};
use rusqlite::Connection;

use super::{
    BOOKINGS, Facts, Kind, MONTHS, OF_BALANCE, OF_CATEGORY, OF_LARGEST, OF_PARTY, OF_YEAR,
    OPEN_INVOICES, Question, RECURRING, TAXES, name_of, question,
};
use crate::chat::judge::Expected;

/// The bound of the question how often a payment was larger, in cents.
const LARGE_PAYMENT: i64 = 50_000;
/// The letters the first word of two parties needs for their names to begin alike.
const MIN_LETTERS_OF_A_SHARED_FIRST_WORD: usize = 5;

pub(super) fn periods(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let mut made = Vec::new();
    let year = facts.year;
    let quarter = facts.latest / 3;
    let (first, last) = (quarter * 3 + 1, quarter * 3 + 3);
    if let Some(spent) = spent_in(conn, (year, first), (year, last))? {
        made.push(figure(
            "breit.quartal",
            format!(
                "Was habe ich im {}. Quartal {year} ausgegeben?",
                quarter + 1
            ),
            spent,
        ));
    }
    if let Some((running, totals)) = &facts.running
        && *running == year + 1
        && totals.spending.iter().take(2).all(|month| month.count > 0)
        && let Some(spent) = spent_in(conn, (year, 11), (*running, 2))?
    {
        made.push(figure(
            "breit.jahreswechsel",
            format!("Was habe ich von November {year} bis Februar {running} zusammen ausgegeben?"),
            spent,
        ));
    }
    let since = facts.latest.saturating_sub(2);
    let today = (i32::from(facts.today.year()), facts.today.month() as usize);
    if let Some(spent) = spent_in(conn, (year, since + 1), today)? {
        made.push(figure(
            "breit.seit_monat",
            format!(
                "Wie viel habe ich seit {} {year} insgesamt ausgegeben?",
                MONTHS[since]
            ),
            spent,
        ));
    }
    Ok(made)
}

/// The spending from the month `from` to the month `to`, both whole, `None` where nothing was spent.
fn spent_in(
    conn: &Connection,
    from: (i32, usize),
    to: (i32, usize),
) -> rusqlite::Result<Option<i64>> {
    let month = |(year, at): (i32, usize)| format!("{year:04}-{at:02}");
    let Some(period) = Period::of_months(&month(from), &month(to)) else {
        return Ok(None);
    };
    let spending = evaluations::period(conn, period)?.total(Side::Spending);
    Ok((spending.count > 0).then_some(spending.cents))
}

fn figure(id: &str, text: String, cents: i64) -> Question {
    question(id, Kind::Figure, text, Expected::amounts(vec![cents])).needing(&[OF_YEAR])
}

/// The bookings of `year` in `direction`, as "Umsätze" lists them.
fn listed(
    conn: &Connection,
    from: Date,
    to: Date,
    direction: BookingDirection,
) -> rusqlite::Result<Vec<page::Listed>> {
    let filter = Filter {
        from: Some(from.to_string()),
        to: Some(to.to_string()),
        direction: Some(direction),
        ..Filter::default()
    };
    page::listed(conn, &filter, u32::MAX, 0)
}

fn year_of(year: i32) -> (Date, Date) {
    let year = i16::try_from(year).unwrap_or(i16::MAX);
    (date(year, 1, 1), date(year, 12, 31))
}

/// How often a payment of the year was larger than a bound, and when the owner last paid the party paid most often.
pub(super) fn bookings(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let year = facts.year;
    let (from, to) = year_of(year);
    let mut made = Vec::new();
    let large = listed(conn, from, to, BookingDirection::Out)?
        .iter()
        .filter(|booking| -booking.cents > LARGE_PAYMENT)
        .count();
    if large > 0 {
        made.push(
            question(
                "breit.wie_oft_ueber",
                Kind::Figure,
                format!(
                    "Wie oft habe ich {year} mehr als {} auf einmal bezahlt?",
                    finanzarchiv2_lib::money::Cents::new(LARGE_PAYMENT)
                ),
                times(large),
            )
            .needing(&[&[BOOKINGS]]),
        );
    }
    let Some(often) = facts.parties.iter().max_by_key(|party| party.sum.count) else {
        return Ok(made);
    };
    let name = name_of(often);
    let mut days: Vec<String> = listed(conn, date(1900, 1, 1), facts.today, BookingDirection::Out)?
        .into_iter()
        .filter(|booking| booking.party.as_deref() == Some(name.as_str()))
        .map(|booking| booking.day)
        .collect();
    days.sort();
    days.dedup();
    if let [.., before, last] = days.as_slice()
        && let (Ok(before), Ok(last)) = (before.parse::<Date>(), last.parse::<Date>())
    {
        made.push(
            question(
                "breit.zuletzt",
                Kind::Figure,
                format!("Wann habe ich zuletzt bei {name} bezahlt?"),
                Expected::Words {
                    right: vec![days::german(last)],
                    others: vec![days::german(before)],
                },
            )
            .needing(&[OF_PARTY]),
        );
    }
    Ok(made)
}

/// A count as an answer names it, and the counts beside it a wrong one would name.
fn times(count: usize) -> Expected {
    let said = |count: usize| {
        let mut said = vec![
            format!("{count} Mal"),
            format!("{count}-mal"),
            format!("{count} Buchungen"),
            format!("{count} Zahlungen"),
        ];
        if count == 1 {
            said.extend(["einmal".into(), "eine Buchung".into(), "1 Buchung".into()]);
        }
        said
    };
    Expected::Words {
        right: said(count),
        others: [count.saturating_sub(1), count + 1]
            .into_iter()
            .filter(|other| *other > 0 && *other != count)
            .flat_map(said)
            .collect(),
    }
}

/// What runs every month, what is still to pay, and what the tax return of the year collects.
pub(super) fn wholes(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let mut made = Vec::new();
    let sums = recurring::sums(&recurring::found(conn, facts.today)?);
    if sums.running > 0 {
        made.push(
            question(
                "breit.laufende_zahlungen",
                Kind::Held,
                "Was kosten mich alle meine laufenden Verträge und Abos zusammen im Monat?".into(),
                Expected::amounts(vec![sums.month]),
            )
            .needing(&[&[RECURRING]]),
        );
    }
    if let Some(unpaid) = unpaid_sum(conn, facts.today)? {
        made.push(
            question(
                "breit.offene_rechnungen",
                Kind::Held,
                "Welche Rechnungen muss ich noch bezahlen, und wie viel ist das zusammen?".into(),
                Expected::amounts(vec![unpaid]),
            )
            .needing(&[&[OPEN_INVOICES]]),
        );
    }
    let collected = taxes::year(conn, facts.year)?;
    if let Some(section) = collected
        .sections
        .iter()
        .filter(|section| section.counted > 0)
        .max_by_key(|section| section.counted)
    {
        made.push(
            question(
                "breit.steuer",
                Kind::Held,
                format!(
                    "Wie viel kann ich für {} bei der Steuer als {} angeben?",
                    facts.year, section.category.label
                ),
                Expected::amounts(vec![section.counted]),
            )
            .needing(&[&[TAXES]]),
        );
    }
    Ok(made)
}

/// The gross of every invoice not paid on `today`, together. `None` where none is open or one has no gross.
fn unpaid_sum(conn: &Connection, today: Date) -> rusqlite::Result<Option<i64>> {
    let mut sum = 0;
    let mut any = false;
    for (document, payment) in invoices::payments(conn, today)? {
        if !payment.is_unpaid() {
            continue;
        }
        let gross = checks::chosen_of(conn, document)?
            .get("gross")
            .and_then(|seen| seen.value.parse::<i64>().ok());
        let Some(gross) = gross else {
            return Ok(None);
        };
        sum += gross;
        any = true;
    }
    Ok(any.then_some(sum))
}

/// The largest money in of the year, and the money on all accounts at the end of a month.
pub(super) fn largest_and_balance(
    conn: &Connection,
    facts: &Facts,
) -> rusqlite::Result<Vec<Question>> {
    let year = facts.year;
    let (from, to) = year_of(year);
    let mut made = Vec::new();
    let mut came_in: Vec<i64> = listed(conn, from, to, BookingDirection::In)?
        .into_iter()
        .map(|booking| booking.cents)
        .collect();
    came_in.sort_unstable_by(|a, b| b.cmp(a));
    if let [first, second, ..] = came_in.as_slice()
        && first != second
    {
        made.push(
            question(
                "breit.groesste_einnahme",
                Kind::Largest,
                format!("Was war {year} der größte Geldeingang auf einen Schlag?"),
                Expected::Amounts {
                    right: vec![*first],
                    others: vec![*second],
                },
            )
            .needing(&[OF_LARGEST]),
        );
    }
    let at = facts.earlier.unwrap_or(facts.latest);
    let end = date(i16::try_from(year).unwrap_or(i16::MAX), (at + 1) as i8, 1).last_of_month();
    if let Some(total) = balances::total_on(&balances::all(conn)?.total, end) {
        made.push(
            question(
                "breit.stand_monatsende",
                Kind::Figure,
                format!(
                    "Wie viel Geld lag Ende {} auf allen meinen Konten zusammen?",
                    facts.month(at)
                ),
                Expected::amounts(vec![total.value()]),
            )
            .needing(&[OF_BALANCE]),
        );
    }
    Ok(made)
}

/// Two parties whose names begin with the same word: what went to one, which the sum of the other or of both is not.
pub(super) fn alike_parties(facts: &Facts) -> Option<Question> {
    let first_word = |name: &str| name.split_whitespace().next().map(str::to_lowercase);
    let (one, other) = facts.parties.iter().enumerate().find_map(|(at, one)| {
        let word = first_word(&name_of(one))
            .filter(|word| word.chars().count() >= MIN_LETTERS_OF_A_SHARED_FIRST_WORD)?;
        facts.parties[at + 1..]
            .iter()
            .find(|other| first_word(&name_of(other)).as_ref() == Some(&word))
            .map(|other| (one, other))
    })?;
    let both = one.sum.cents + other.sum.cents;
    Some(
        question(
            "breit.aehnlicher_name",
            Kind::Figure,
            format!("Wie viel ging {} an {}?", facts.year, name_of(one)),
            Expected::Amounts {
                right: vec![one.sum.cents],
                others: vec![other.sum.cents, both],
            },
        )
        .needing(&[OF_PARTY]),
    )
}

/// A category booked in every month of the year that has spending but one: what went to it in that month, which is
/// nothing, a fact of the archive.
pub(super) fn month_without(
    conn: &Connection,
    facts: &Facts,
) -> rusqlite::Result<Option<Question>> {
    let months = super::spending_months(&facts.this);
    let mut of_months: Vec<(usize, Totals)> = Vec::new();
    for at in &months {
        let month = format!("{:04}-{:02}", facts.year, at + 1);
        if let Some(period) = Period::of_months(&month, &month) {
            of_months.push((*at, evaluations::period(conn, period)?));
        }
    }
    let booked = |totals: &Totals, name: &str| {
        totals
            .categories
            .iter()
            .any(|part| part.name.as_deref() == Some(name) && part.sum.count > 0)
    };
    for category in &facts.categories {
        let name = name_of(category);
        let missing: Vec<usize> = of_months
            .iter()
            .filter(|(_, totals)| !booked(totals, &name))
            .map(|(at, _)| *at)
            .collect();
        if let [only] = missing.as_slice()
            && of_months.len() > 2
        {
            return Ok(Some(
                question(
                    "breit.monat_ohne",
                    Kind::Figure,
                    format!(
                        "Was habe ich im {} für {name} ausgegeben?",
                        facts.month(*only)
                    ),
                    Expected::Nothing,
                )
                .needing(&[OF_CATEGORY]),
            ));
        }
    }
    Ok(None)
}
