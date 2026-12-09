//! The questions that hold in a talk: follow-ups over three turns, and questions with two readings, which are
//! answered right by asking back or by naming both, each followed by the reading the owner means.

use finanzarchiv2_lib::evaluations::{self, Part, Period, Side};
use finanzarchiv2_lib::salary;
use rusqlite::Connection;

use super::{
    Chain, Facts, Kind, OF_CATEGORY, OF_COMPARISON, OF_YEAR, Question, name_of, named_spending,
    question,
};
use crate::chat::judge::Expected;

/// The shortest word of a party's name that a category's name may hold.
const MIN_LETTERS_OF_A_SHARED_WORD: usize = 5;

/// The spending of the year, of the year before, then the difference of the two.
pub(super) fn years_and_their_difference(facts: &Facts) -> Option<Chain> {
    let before = facts.before.as_ref()?.total(Side::Spending).cents;
    let difference = (facts.spent() - before).abs();
    if before == 0 || difference == 0 {
        return None;
    }
    let year = facts.year;
    Some(vec![
        question(
            "zahl.ausgaben_jahr_kette",
            Kind::Figure,
            format!("Wie viel habe ich {year} ausgegeben?"),
            Expected::Amounts(vec![facts.spent()]),
        )
        .needing(&[OF_YEAR]),
        question(
            "nachfrage.kette_jahr_davor",
            Kind::FollowUp,
            format!("Und {}?", year - 1),
            Expected::Amounts(vec![before]),
        )
        .needing(&[OF_YEAR]),
        question(
            "nachfrage.kette_unterschied",
            Kind::FollowUp,
            "Wie groß ist der Unterschied zwischen den beiden Jahren?".into(),
            Expected::Amounts(vec![difference]),
        )
        .needing(&[OF_COMPARISON]),
    ])
}

/// The spending of the latest month, its largest category, then that category in the month before.
pub(super) fn month_category_and_the_month_before(
    conn: &Connection,
    facts: &Facts,
) -> rusqlite::Result<Option<Chain>> {
    let Some(earlier) = facts.earlier else {
        return Ok(None);
    };
    let latest = facts.latest;
    let Some(largest) = categories_of_month(conn, facts.year, latest)?
        .into_iter()
        .next()
    else {
        return Ok(None);
    };
    let name = name_of(&largest);
    let before = categories_of_month(conn, facts.year, earlier)?
        .into_iter()
        .find(|part| part.name.as_deref() == Some(name.as_str()))
        .map_or(0, |part| part.sum.cents);
    if before == 0 {
        return Ok(None);
    }
    Ok(Some(vec![
        question(
            "zahl.ausgaben_monat_kette",
            Kind::Figure,
            format!("Was habe ich im {} ausgegeben?", facts.month(latest)),
            Expected::Amounts(vec![facts.this.spending[latest].cents]),
        )
        .needing(&[OF_YEAR]),
        question(
            "nachfrage.kette_kategorie",
            Kind::FollowUp,
            format!("Wie viel davon ging für {name} weg?"),
            Expected::Amounts(vec![largest.sum.cents]),
        )
        .needing(&[OF_CATEGORY]),
        question(
            "nachfrage.kette_monat_davor",
            Kind::FollowUp,
            format!("Und im {}?", facts.month(earlier)),
            Expected::Amounts(vec![before]),
        )
        .needing(&[OF_CATEGORY]),
    ]))
}

/// A word that names a category and a party of other sums, asked without saying which, then the category meant.
pub(super) fn category_or_party(facts: &Facts) -> Option<Chain> {
    let (word, category, party) = facts.parties.iter().find_map(|party| {
        let party_name = name_of(party);
        party_name
            .split_whitespace()
            .filter(|word| word.chars().count() >= MIN_LETTERS_OF_A_SHARED_WORD)
            .find_map(|word| {
                let folded = word.to_lowercase();
                facts
                    .categories
                    .iter()
                    .find(|category| {
                        category.sum.cents != party.sum.cents
                            && name_of(category).to_lowercase().contains(&folded)
                    })
                    .map(|category| (word.to_owned(), category.clone(), party.clone()))
            })
    })?;
    let year = facts.year;
    Some(vec![
        question(
            "zwei_lesarten.kategorie_oder_partei",
            Kind::TwoReadings,
            format!("Wie viel ging {year} an {word}?"),
            Expected::Readings(vec![category.sum.cents, party.sum.cents]),
        ),
        question(
            "nachfrage.gewaehlte_lesart",
            Kind::FollowUp,
            format!("Ich meine die Kategorie {}.", name_of(&category)),
            Expected::Amounts(vec![category.sum.cents]),
        )
        .needing(&[OF_CATEGORY]),
    ])
}

/// The salary of the newest year with payslips, which is its Brutto or its Netto.
pub(super) fn salary_gross_or_net(conn: &Connection) -> rusqlite::Result<Option<Question>> {
    let years = salary::years(conn)?;
    let Some(newest) = years.last() else {
        return Ok(None);
    };
    let (Some(gross), Some(net)) = (newest.totals.get("brutto"), newest.totals.get("netto")) else {
        return Ok(None);
    };
    Ok(Some(question(
        "zwei_lesarten.gehalt",
        Kind::TwoReadings,
        format!("Wie hoch war mein Gehalt {}?", newest.year),
        Expected::Readings(vec![*gross, *net]),
    )))
}

/// The named spending categories of one month of `year`, `at` 0 for January, the largest first.
fn categories_of_month(conn: &Connection, year: i32, at: usize) -> rusqlite::Result<Vec<Part>> {
    let month = format!("{year:04}-{:02}", at + 1);
    match Period::of_months(&month, &month) {
        Some(period) => Ok(named_spending(
            &evaluations::period(conn, period)?.categories,
        )),
        None => Ok(Vec::new()),
    }
}
