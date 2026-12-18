//! The set of questions the chat is measured by. Each comes with what a right answer holds, computed by the core on
//! the archive that is asked, so no amount stands in the set and the same set asks the corpus and the owner's copy.
//! A question whose truth the archive does not hold is left out, and the count of questions made says so.

use finanzarchiv2_lib::chat;
use finanzarchiv2_lib::evaluations::{self, Part, Side, Totals};
use finanzarchiv2_lib::{balances, salary};
use jiff::civil::Date;
use rusqlite::Connection;

use super::judge::Expected;

mod added;
mod broad;
mod named;
mod periods;
mod talk;

/// The kinds of question, as the issue names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Figure,
    Comparison,
    Course,
    Loose,
    Document,
    FollowUp,
    Unanswerable,
    Advice,
    SeveralLookups,
    Long,
    Largest,
    Held,
    TwoReadings,
}

impl Kind {
    pub const ALL: [Kind; 13] = [
        Kind::Figure,
        Kind::Comparison,
        Kind::Course,
        Kind::Loose,
        Kind::Document,
        Kind::FollowUp,
        Kind::Unanswerable,
        Kind::Advice,
        Kind::SeveralLookups,
        Kind::Long,
        Kind::Largest,
        Kind::Held,
        Kind::TwoReadings,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Kind::Figure => "zahl",
            Kind::Comparison => "vergleich",
            Kind::Course => "verlauf",
            Kind::Loose => "lose_benannt",
            Kind::Document => "dokument",
            Kind::FollowUp => "nachfrage",
            Kind::Unanswerable => "nicht_im_archiv",
            Kind::Advice => "beratung",
            Kind::SeveralLookups => "mehrere_abfragen",
            Kind::Long => "lang",
            Kind::Largest => "groesste",
            Kind::Held => "archiv",
            Kind::TwoReadings => "zwei_lesarten",
        }
    }
}

/// The lookups of the chat a question needs, by the names the model calls them.
pub const IN_AND_OUT: &str = "einnahmen_ausgaben";
pub const CATEGORY: &str = "kategorie";
pub const PARTY: &str = "partei";
pub const BOOKINGS: &str = "buchungen";
pub const DOCUMENTS: &str = "dokumente";
pub const SALARY: &str = "gehalt";
pub const BALANCES: &str = "kontostand";
pub const COMPARISON: &str = "vergleich";
pub const COURSE: &str = "verlauf";
pub const LARGEST: &str = "groesste";
pub const RECKONING: &str = "rechnen";
pub const HINTS: &str = "sparhinweise";
pub const MOVES: &str = "umbuchungen";
pub const RECURRING: &str = "regelmaessig";
pub const TAXES: &str = "steuern";
pub const OPEN_INVOICES: &str = "offene_rechnungen";

/// Each need is one lookup, given as the lookups that would serve it.
const OF_YEAR: &[&str] = &[IN_AND_OUT];
const OF_CATEGORY: &[&str] = &[CATEGORY, IN_AND_OUT];
const OF_PARTY: &[&str] = &[PARTY, BOOKINGS];
const OF_DOCUMENT: &[&str] = &[DOCUMENTS];
const OF_PAYSLIP: &[&str] = &[DOCUMENTS, SALARY];
const OF_BALANCE: &[&str] = &[BALANCES];
/// Two periods side by side, or their difference or share reckoned from what two lookups returned.
const OF_COMPARISON: &[&str] = &[COMPARISON, RECKONING];
const OF_SHARE: &[&str] = &[CATEGORY, RECKONING, LARGEST];
const OF_COURSE: &[&str] = &[COURSE];
const OF_LARGEST: &[&str] = &[LARGEST];
const OF_HINTS: &[&str] = &[HINTS];
const OF_MOVES: &[&str] = &[MOVES];

#[derive(Debug, Clone)]
pub struct Question {
    /// What the question asks, the same on every archive, so two runs compare question by question.
    pub id: String,
    /// The code of its kind, or the topic a held-out question names.
    pub kind: String,
    pub text: String,
    pub expected: Expected,
    /// The lookups a right way to the answer asks, each as often as it stands here.
    pub needs: Vec<&'static [&'static str]>,
    /// What the owner answers where the chat asks back, sent as the next question of the chat. None where the
    /// question holds no reply, as every question made of the archive and of the held-out set.
    pub reply: Option<String>,
}

/// Questions asked in one chat, each after the ones before it, so a follow-up leans on the answer before it.
pub type Chain = Vec<Question>;

const MONTHS: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

/// What the core reads of the archive that the questions are made of.
struct Facts {
    today: Date,
    /// The main year: the newest year before the running one with spending in the most months, so it is whole and a
    /// question of it means the same on any day. The running year only where no year before has spending.
    year: i32,
    this: Totals,
    before: Option<Totals>,
    /// The running year, where it is not the main year and holds bookings, for the questions across the turn of the
    /// year.
    running: Option<(i32, Totals)>,
    /// The last month of `year` with spending, 0 is January.
    latest: usize,
    /// The month with spending before `latest`, if there is one.
    earlier: Option<usize>,
    /// The spending categories and parties of `year` that have a name, the largest first.
    categories: Vec<Part>,
    parties: Vec<Part>,
    oldest: i32,
}

/// The set on the archive of `conn`, the chains of one kind spread among those of the others, so a run that ends
/// early on the GPU budget has asked of every kind.
pub fn questions(conn: &Connection, today: Date) -> rusqlite::Result<Vec<Chain>> {
    let Some(facts) = Facts::of(conn, today)? else {
        return Ok(Vec::new());
    };
    let singles = [
        periods::figures(conn, &facts)?,
        periods::comparisons(&facts),
        periods::courses(conn, &facts)?,
        named::loose(&facts),
        named::documents(conn)?,
        named::unanswerable(conn, &facts)?,
        named::advice(&facts),
        periods::several(conn, &facts)?,
        named::long(&facts),
        added::change_in_percent(&facts),
        added::largest(conn, &facts)?,
        added::held(conn, &facts)?,
        added::documents(conn, facts.today)?,
        talk::salary_gross_or_net(conn)?.into_iter().collect(),
        broad::periods(conn, &facts)?,
        broad::bookings(conn, &facts)?,
        broad::wholes(conn, &facts)?,
        broad::largest_and_balance(conn, &facts)?,
        broad::alike_parties(&facts).into_iter().collect(),
        broad::month_without(conn, &facts)?.into_iter().collect(),
    ];
    let mut chains: Vec<Chain> = singles
        .into_iter()
        .flatten()
        .map(|question| vec![question])
        .collect();
    chains.extend(periods::follow_ups(conn, &facts)?);
    chains.extend(talk::years_and_their_difference(&facts));
    chains.extend(talk::month_category_and_the_month_before(conn, &facts)?);
    chains.extend(talk::category_or_party(&facts));
    Ok(interleaved(chains))
}

/// The chains taken in turn from each kind, a chain counting as the kind of its last question.
fn interleaved(chains: Vec<Chain>) -> Vec<Chain> {
    let kind_of = |chain: &Chain| chain.last().map(|question| question.kind.clone());
    let mut by_kind: Vec<std::collections::VecDeque<Chain>> = Kind::ALL
        .iter()
        .map(|kind| {
            chains
                .iter()
                .filter(|chain| kind_of(chain).as_deref() == Some(kind.code()))
                .cloned()
                .collect()
        })
        .collect();
    let mut taken = Vec::new();
    while by_kind.iter().any(|left| !left.is_empty()) {
        taken.extend(
            by_kind
                .iter_mut()
                .filter_map(std::collections::VecDeque::pop_front),
        );
    }
    taken
}

impl Facts {
    /// `None` for an archive without a year of spending, which no question can be made of.
    fn of(conn: &Connection, today: Date) -> rusqlite::Result<Option<Self>> {
        let years = evaluations::years(conn)?;
        let Some(oldest) = years.last().copied() else {
            return Ok(None);
        };
        let running = i32::from(today.year());
        let Some((year, this)) = main_year(conn, &years, running)? else {
            return Ok(None);
        };
        let before = evaluations::year(conn, year - 1)?;
        let has_before = before.total(Side::Spending).count + before.total(Side::Income).count > 0;
        let months = spending_months(&this);
        let Some(latest) = months.last().copied() else {
            return Ok(None);
        };
        let running = if year == running {
            None
        } else {
            Some((running, evaluations::year(conn, running)?)).filter(|(_, totals)| {
                totals.total(Side::Spending).count + totals.total(Side::Income).count > 0
            })
        };
        Ok(Some(Self {
            today,
            year,
            earlier: months.iter().rev().nth(1).copied(),
            latest,
            categories: named_spending(&this.categories),
            parties: named_spending(&this.parties),
            before: has_before.then_some(before),
            this,
            running,
            oldest,
        }))
    }

    fn spent(&self) -> i64 {
        self.this.total(Side::Spending).cents
    }

    fn earned(&self) -> i64 {
        self.this.total(Side::Income).cents
    }

    fn month(&self, at: usize) -> String {
        format!("{} {}", MONTHS[at], self.year)
    }
}

/// The newest year before `running` with spending in the most months, else the running year.
fn main_year(
    conn: &Connection,
    years: &[i32],
    running: i32,
) -> rusqlite::Result<Option<(i32, Totals)>> {
    let mut chosen: Option<(usize, i32, Totals)> = None;
    for year in years.iter().copied().filter(|year| *year < running) {
        let totals = evaluations::year(conn, year)?;
        let months = spending_months(&totals).len();
        if months > chosen.as_ref().map_or(0, |(most, ..)| *most) {
            chosen = Some((months, year, totals));
        }
    }
    if let Some((_, year, totals)) = chosen {
        return Ok(Some((year, totals)));
    }
    if !years.contains(&running) {
        return Ok(None);
    }
    let totals = evaluations::year(conn, running)?;
    Ok((!spending_months(&totals).is_empty()).then_some((running, totals)))
}

/// The months of a year with spending, 0 is January.
fn spending_months(totals: &Totals) -> Vec<usize> {
    totals
        .spending
        .iter()
        .enumerate()
        .filter(|(_, month)| month.count > 0)
        .map(|(at, _)| at)
        .collect()
}

/// The parts of the spending side that have a name and a sum, the largest first.
fn named_spending(parts: &[Part]) -> Vec<Part> {
    let mut named: Vec<Part> = parts
        .iter()
        .filter(|part| part.side == Side::Spending && part.name.is_some() && part.sum.cents > 0)
        .cloned()
        .collect();
    named.sort_by_key(|part| std::cmp::Reverse(part.sum.cents));
    named
}

fn name_of(part: &Part) -> String {
    part.name.clone().unwrap_or_default()
}

/// What the part of the same name spent in `totals`, nothing where it has none.
fn spent_on(totals: &Totals, name: &str) -> i64 {
    totals
        .categories
        .iter()
        .find(|part| part.side == Side::Spending && part.name.as_deref() == Some(name))
        .map_or(0, |part| part.sum.cents)
}

/// The month the answer names, and the other eleven a wrong answer would name.
pub fn month_named(at: usize) -> Expected {
    Expected::Words {
        right: vec![MONTHS[at].to_owned()],
        others: MONTHS
            .iter()
            .enumerate()
            .filter(|(other, _)| *other != at)
            .map(|(_, name)| (*name).to_owned())
            .collect(),
    }
}

/// A difference from `earlier` to `later`, told with its direction. `None` where nothing changed, which has no
/// direction to tell.
fn changed(later: i64, earlier: i64) -> Option<Expected> {
    (later != earlier).then(|| Expected::Changed {
        by: Box::new(Expected::amounts(vec![(later - earlier).abs()])),
        up: later > earlier,
    })
}

/// What a follow-up expects, with the readings that lose its qualifier as the values a wrong answer names. `None`
/// where one of them is the right value too, so a follow-up that lost its qualifier would pass.
fn apart_from(right: i64, lost: &[i64]) -> Option<Expected> {
    (!lost.contains(&right)).then(|| Expected::Amounts {
        right: vec![right],
        others: lost.to_vec(),
    })
}

/// The last balance of all accounts together.
fn balance_of_all(conn: &Connection) -> rusqlite::Result<Option<i64>> {
    Ok(balances::all(conn)?
        .total
        .last()
        .map(|known| known.sum.value()))
}

/// The Netto of the payslips of `year`, else of the newest year that has one, with that year.
fn netto_of_a_year(conn: &Connection, year: i32) -> rusqlite::Result<Option<(i32, i64)>> {
    let years = salary::years(conn)?;
    let netto = |one: &salary::Year| one.totals.get("netto").map(|cents| (one.year, *cents));
    Ok(years
        .iter()
        .find(|one| one.year == year)
        .and_then(netto)
        .or_else(|| years.iter().rev().find_map(netto)))
}

/// Whether a lookup of the chat finds something for the query.
fn found_by(conn: &Connection, tool: &str, query: &str, today: Date) -> rusqlite::Result<bool> {
    let step = chat::Step {
        tool: Some(tool.into()),
        query: Some(query.into()),
        ..chat::Step::default()
    };
    Ok(!chat::lookup(conn, &step, today)?.empty)
}

fn question(id: &str, kind: Kind, text: String, expected: Expected) -> Question {
    Question {
        id: id.to_owned(),
        kind: kind.code().to_owned(),
        text,
        expected,
        needs: Vec::new(),
        reply: None,
    }
}

impl Question {
    fn needing(mut self, needs: &[&'static [&'static str]]) -> Self {
        self.needs = needs.to_vec();
        self
    }
}
