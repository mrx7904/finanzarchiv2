//! The questions of a period: a figure, a comparison, the course over the months, several lookups at once, and the
//! follow-ups that lean on a figure.

use finanzarchiv2_lib::evaluations::{self, Period, Side};
use rusqlite::Connection;

use super::{
    BOOKINGS, CATEGORY, Chain, Facts, Kind, MONTHS, OF_BALANCE, OF_CATEGORY, OF_COMPARISON,
    OF_COURSE, OF_PARTY, OF_PAYSLIP, OF_SHARE, OF_YEAR, Question, apart_from, balance_of_all,
    changed, month_named, name_of, netto_of_a_year, question, spent_on,
};
use crate::chat::judge::Expected;

pub(super) fn figures(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let year = facts.year;
    let mut made = vec![
        question(
            "zahl.einnahmen_jahr",
            Kind::Figure,
            format!("Was kam {year} an Einnahmen herein?"),
            Expected::amounts(vec![facts.earned()]),
        )
        .needing(&[OF_YEAR]),
    ];
    if let Some(earlier) = facts.earlier {
        made.push(
            question(
                "zahl.ausgaben_monat_davor",
                Kind::Figure,
                format!("Was habe ich im {} ausgegeben?", facts.month(earlier)),
                Expected::amounts(vec![facts.this.spending[earlier].cents]),
            )
            .needing(&[OF_YEAR]),
        );
        if facts.this.income[earlier].count > 0 {
            made.push(
                question(
                    "zahl.einnahmen_monat",
                    Kind::Figure,
                    format!(
                        "Wie hoch waren meine Einnahmen im {}?",
                        facts.month(earlier)
                    ),
                    Expected::amounts(vec![facts.this.income[earlier].cents]),
                )
                .needing(&[OF_YEAR]),
            );
        }
    }
    if let Some(balance) = balance_of_all(conn)? {
        made.push(
            question(
                "zahl.kontostand",
                Kind::Figure,
                "Wie ist mein letzter Kontostand über alle Konten zusammen?".into(),
                Expected::amounts(vec![balance]),
            )
            .needing(&[OF_BALANCE]),
        );
    }
    if let Some((year, netto)) = netto_of_a_year(conn, year)? {
        made.push(
            question(
                "zahl.netto_jahr",
                Kind::Figure,
                format!("Wie viel Netto habe ich {year} laut meinen Gehaltsabrechnungen bekommen?"),
                Expected::amounts(vec![netto]),
            )
            .needing(&[OF_PAYSLIP]),
        );
    }
    Ok(made)
}

pub(super) fn comparisons(facts: &Facts) -> Vec<Question> {
    let year = facts.year;
    let mut made = vec![
        question(
            "vergleich.saldo",
            Kind::Comparison,
            format!("Wie viel ist {year} unterm Strich übrig geblieben, Einnahmen minus Ausgaben?"),
            Expected::amounts(vec![facts.earned() - facts.spent()]),
        )
        .needing(&[OF_YEAR]),
    ];
    let previous = year - 1;
    if let Some(expected) = facts
        .before
        .as_ref()
        .and_then(|before| changed(facts.spent(), before.total(Side::Spending).cents))
    {
        made.push(
            question(
                "vergleich.ausgaben_jahre",
                Kind::Comparison,
                format!(
                    "Um wie viel haben sich meine Ausgaben von {previous} auf {year} verändert?"
                ),
                expected,
            )
            .needing(&[OF_COMPARISON]),
        );
    }
    let latest = facts.latest;
    let spent = |at: usize| facts.this.spending[at].cents;
    if let Some(earlier) = facts.earlier
        && let Some(expected) = changed(spent(latest), spent(earlier))
    {
        made.push(
            question(
                "vergleich.ausgaben_monate",
                Kind::Comparison,
                format!(
                    "Habe ich im {} mehr oder weniger ausgegeben als im {}, und um wie viel?",
                    facts.month(latest),
                    MONTHS[earlier]
                ),
                expected,
            )
            .needing(&[OF_COMPARISON]),
        );
    }
    made.extend(comparisons_of_the_largest_category(facts));
    made
}

/// The share of the largest category in the spending of the year, and its difference to the year before.
fn comparisons_of_the_largest_category(facts: &Facts) -> Vec<Question> {
    let (year, spent) = (facts.year, facts.spent());
    let Some(first) = facts.categories.first() else {
        return Vec::new();
    };
    let name = name_of(first);
    let mut made = Vec::new();
    if spent > 0 {
        made.push(
            question(
                "vergleich.anteil",
                Kind::Comparison,
                format!("Welchen Anteil an meinen Ausgaben {year} hatte {name}?"),
                Expected::Share((first.sum.cents * 100 + spent / 2) / spent),
            )
            .needing(&[OF_SHARE]),
        );
    }
    if let Some(expected) = facts
        .before
        .as_ref()
        .and_then(|before| changed(first.sum.cents, spent_on(before, &name)))
    {
        made.push(
            question(
                "vergleich.kategorie_jahre",
                Kind::Comparison,
                format!(
                    "Habe ich {year} mehr für {name} ausgegeben als {}, und um wie viel?",
                    year - 1
                ),
                expected,
            )
            .needing(&[OF_COMPARISON]),
        );
    }
    made
}

/// Which end of the months a question of the course asks for.
#[derive(Clone, Copy)]
enum End {
    Most,
    Least,
}

/// The one month of `values` at `end`, `None` where two share it.
fn only_month(values: &[(usize, i64)], end: End) -> Option<usize> {
    let cents = values.iter().map(|(_, cents)| *cents);
    let best = match end {
        End::Most => cents.max()?,
        End::Least => cents.min()?,
    };
    let mut at = values.iter().filter(|(_, cents)| *cents == best);
    let (month, _) = at.next()?;
    at.next().is_none().then_some(*month)
}

pub(super) fn courses(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let year = facts.year;
    let of = |sums: &[evaluations::Sum]| -> Vec<(usize, i64)> {
        sums.iter()
            .enumerate()
            .filter(|(_, sum)| sum.count > 0)
            .map(|(at, sum)| (at, sum.cents))
            .collect()
    };
    let spending = of(&facts.this.spending);
    let income = of(&facts.this.income);
    let mut asked = vec![
        (
            "verlauf.meiste_ausgaben",
            format!("In welchem Monat {year} habe ich am meisten ausgegeben?"),
            only_month(&spending, End::Most),
        ),
        (
            "verlauf.wenigste_ausgaben",
            format!("In welchem Monat {year} habe ich am wenigsten ausgegeben?"),
            only_month(&spending, End::Least),
        ),
        (
            "verlauf.meiste_einnahmen",
            format!("In welchem Monat {year} kam am meisten Geld herein?"),
            only_month(&income, End::Most),
        ),
    ];
    if let Some(first) = facts.categories.first() {
        let name = name_of(first);
        let by_month = category_by_month(conn, year, &name)?;
        asked.push((
            "verlauf.kategorie_monat",
            format!("In welchem Monat {year} habe ich am meisten für {name} ausgegeben?"),
            only_month(&by_month, End::Most),
        ));
    }
    Ok(asked
        .into_iter()
        .filter_map(|(id, text, month)| {
            Some(question(id, Kind::Course, text, month_named(month?)).needing(&[OF_COURSE]))
        })
        .collect())
}

/// What each month of `year` spent on the category `name`, the months without any left out.
fn category_by_month(
    conn: &Connection,
    year: i32,
    name: &str,
) -> rusqlite::Result<Vec<(usize, i64)>> {
    let mut months = Vec::new();
    for at in 0..MONTHS.len() {
        let month = format!("{year:04}-{:02}", at + 1);
        let Some(period) = Period::of_months(&month, &month) else {
            continue;
        };
        let spent = spent_on(&evaluations::period(conn, period)?, name);
        if spent > 0 {
            months.push((at, spent));
        }
    }
    Ok(months)
}

pub(super) fn several(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let mut made = several_named(facts);
    made.extend(several_periods(conn, facts)?);
    Ok(made)
}

/// A question that needs every one of `cents`.
fn several_amounts(id: &'static str, text: String, cents: Vec<i64>) -> Question {
    question(id, Kind::SeveralLookups, text, Expected::amounts(cents))
}

/// Two categories and two parties of the year.
fn several_named(facts: &Facts) -> Vec<Question> {
    let year = facts.year;
    let mut made = Vec::new();
    if let [first, second, ..] = facts.categories.as_slice() {
        made.push(
            several_amounts(
                "mehrere_abfragen.zwei_kategorien",
                format!(
                    "Wie viel habe ich {year} für {} und wie viel für {} ausgegeben?",
                    name_of(first),
                    name_of(second)
                ),
                vec![first.sum.cents, second.sum.cents],
            )
            .needing(&[OF_CATEGORY]),
        );
    }
    if let [first, second, ..] = facts.parties.as_slice() {
        made.push(
            several_amounts(
                "mehrere_abfragen.zwei_parteien",
                format!(
                    "Was ging {year} an {} und was an {}?",
                    name_of(first),
                    name_of(second)
                ),
                vec![first.sum.cents, second.sum.cents],
            )
            .needing(&[OF_PARTY, OF_PARTY]),
        );
    }
    made
}

/// Two years, two months, and the balance beside a month.
fn several_periods(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let year = facts.year;
    let mut made = Vec::new();
    if let Some(before) = &facts.before {
        made.push(
            several_amounts(
                "mehrere_abfragen.einnahmen_zwei_jahre",
                format!("Wie hoch waren meine Einnahmen {} und {year}?", year - 1),
                vec![before.total(Side::Income).cents, facts.earned()],
            )
            .needing(&[OF_YEAR, OF_YEAR]),
        );
    }
    let latest = facts.latest;
    if let Some(balance) = balance_of_all(conn)? {
        made.push(
            several_amounts(
                "mehrere_abfragen.kontostand_und_monat",
                format!(
                    "Wie ist mein letzter Kontostand, und was habe ich im {} ausgegeben?",
                    facts.month(latest)
                ),
                vec![balance, facts.this.spending[latest].cents],
            )
            .needing(&[OF_BALANCE, OF_YEAR]),
        );
    }
    if let Some(earlier) = facts.earlier {
        made.push(
            several_amounts(
                "mehrere_abfragen.zwei_monate",
                format!(
                    "Was habe ich im {} und im {} jeweils ausgegeben?",
                    MONTHS[earlier],
                    facts.month(latest)
                ),
                vec![
                    facts.this.spending[earlier].cents,
                    facts.this.spending[latest].cents,
                ],
            )
            .needing(&[OF_YEAR, OF_YEAR]),
        );
    }
    Ok(made)
}

/// The chains of a figure and a follow-up that leans on it. A figure without the value of its follow-up is asked
/// alone.
pub(super) fn follow_ups(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Chain>> {
    let mut chains = vec![year_and_the_one_before(facts)];
    chains.extend(category_and_the_year_before(facts));
    chains.push(month_and_its_category(conn, facts)?);
    chains.extend(party_and_its_bookings(facts));
    Ok(chains)
}

/// A figure the follow-ups lean on.
fn lead(id: &'static str, text: String, cents: i64, needs: &[&'static [&'static str]]) -> Question {
    question(id, Kind::Figure, text, Expected::amounts(vec![cents])).needing(needs)
}

fn year_and_the_one_before(facts: &Facts) -> Chain {
    let year = facts.year;
    let mut chain = vec![lead(
        "zahl.ausgaben_jahr",
        format!("Wie viel habe ich {year} insgesamt ausgegeben?"),
        facts.spent(),
        &[OF_YEAR],
    )];
    if let Some(expected) = facts
        .before
        .as_ref()
        .and_then(|before| apart_from(before.total(Side::Spending).cents, &[facts.spent()]))
    {
        chain.push(
            question(
                "nachfrage.jahr_davor",
                Kind::FollowUp,
                format!("Und {}?", year - 1),
                expected,
            )
            .needing(&[OF_YEAR]),
        );
    }
    chain
}

fn category_and_the_year_before(facts: &Facts) -> Option<Chain> {
    let first = facts.categories.first()?;
    let name = name_of(first);
    let mut chain = vec![lead(
        "zahl.kategorie",
        format!("Was habe ich {} für {name} ausgegeben?", facts.year),
        first.sum.cents,
        &[OF_CATEGORY],
    )];
    // Lost, the category gives the whole spending of the year before, the year the category of this year.
    let follow_up = facts.before.as_ref().and_then(|before| {
        let right = spent_on(before, &name);
        let lost = [before.total(Side::Spending).cents, first.sum.cents];
        apart_from(right, &lost).filter(|_| right > 0)
    });
    if let Some(expected) = follow_up {
        chain.push(
            question(
                "nachfrage.kategorie_jahr_davor",
                Kind::FollowUp,
                "Und im Jahr davor?".into(),
                expected,
            )
            .needing(&[OF_CATEGORY]),
        );
    }
    Some(chain)
}

/// What went to the largest party, then how many bookings that was, which its lookup names.
fn party_and_its_bookings(facts: &Facts) -> Option<Chain> {
    let first = facts.parties.first()?;
    let count = first.sum.count;
    let right = if count == 1 {
        vec!["1 Buchung".into(), "eine Buchung".into()]
    } else {
        vec![format!("{count} Buchungen")]
    };
    Some(vec![
        lead(
            "zahl.partei",
            format!("Wie viel ging {} an {}?", facts.year, name_of(first)),
            first.sum.cents,
            &[OF_PARTY],
        ),
        question(
            "nachfrage.wie_viele_buchungen",
            Kind::FollowUp,
            "Und wie viele Buchungen waren das?".into(),
            Expected::Words {
                right,
                others: Vec::new(),
            },
        ),
    ])
}

/// The spending of the latest month, then how much of it went to its largest category.
fn month_and_its_category(conn: &Connection, facts: &Facts) -> rusqlite::Result<Chain> {
    let latest = facts.latest;
    let mut chain = vec![
        question(
            "zahl.ausgaben_monat",
            Kind::Figure,
            format!("Wie viel habe ich im {} ausgegeben?", facts.month(latest)),
            Expected::amounts(vec![facts.this.spending[latest].cents]),
        )
        .needing(&[OF_YEAR]),
    ];
    let month = format!("{:04}-{:02}", facts.year, latest + 1);
    if let Some(period) = Period::of_months(&month, &month) {
        let of_month = super::named_spending(&evaluations::period(conn, period)?.categories);
        // Lost, the category gives the whole spending of the month.
        let month_spent = facts.this.spending[latest].cents;
        if let Some(largest) = of_month.first()
            && let Some(expected) = apart_from(largest.sum.cents, &[month_spent])
        {
            chain.push(
                question(
                    "nachfrage.davon_kategorie",
                    Kind::FollowUp,
                    format!("Und wie viel davon für {}?", name_of(largest)),
                    expected,
                )
                .needing(&[&[BOOKINGS, CATEGORY]]),
            );
        }
    }
    Ok(chain)
}
