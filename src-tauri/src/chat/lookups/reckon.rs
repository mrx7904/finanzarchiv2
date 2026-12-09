//! The reckoning by code: a sum, a difference, a share or a mean of amounts the lookups before it returned. An amount
//! no lookup returned is refused, so the model can name a reckoned figure without writing a number of its own.

use std::collections::BTreeSet;

use super::{LookedUp, Step, percent};
use crate::chat::amounts::without_sign;
use crate::money::Cents;

/// An amount the model gave, read.
struct Given {
    cents: i64,
    /// As the lookups write it, without its sign.
    written: String,
}

/// An amount as the model wrote it, "1.234,56 €", "-78,10 €" or "1234.56", or none where it is no amount.
fn read(text: &str) -> Option<Given> {
    let trimmed = text.trim();
    let (negative, unsigned) = match trimmed.strip_prefix(['-', '−']) {
        Some(rest) => (true, rest.trim()),
        None => (false, trimmed.trim_start_matches('+').trim()),
    };
    let cents = Cents::parse_de(unsigned)
        .ok()
        .or_else(|| Cents::parse_decimal(unsigned))?
        .value();
    Some(Given {
        cents: if negative { -cents } else { cents },
        written: without_sign(&Cents::new(cents).to_string()),
    })
}

pub(super) fn reckoning(step: &Step, known: &BTreeSet<String>) -> LookedUp {
    let mut given = Vec::new();
    let mut refused = Vec::new();
    for text in &step.amounts {
        match read(text) {
            Some(amount) if known.contains(&amount.written) => given.push(amount),
            _ => refused.push(text.trim().to_owned()),
        }
    }
    if !refused.is_empty() {
        return refusal(format!(
            "Nicht gerechnet: {} steht in keinem Ergebnis einer Abfrage. Gib nur Beträge genau so an, wie eine Abfrage sie geliefert hat.",
            refused.join(", ")
        ));
    }
    let cents: Vec<i64> = given.iter().map(|amount| amount.cents).collect();
    let what = step.what.as_deref().unwrap_or("summe");
    match (what, cents.as_slice()) {
        (_, []) => refusal("Nicht gerechnet: amounts braucht mindestens einen Betrag.".to_owned()),
        ("differenz", [first, rest @ ..]) if !rest.is_empty() => difference(*first, rest),
        ("anteil", [part, whole]) => share(*part, *whole),
        ("anteil", _) => refusal(
            "Nicht gerechnet: anteil braucht genau zwei Beträge, den Teil und das Ganze."
                .to_owned(),
        ),
        ("differenz", _) => {
            refusal("Nicht gerechnet: differenz braucht mindestens zwei Beträge.".to_owned())
        }
        ("mittelwert", all) => mean(all),
        (_, all) => sum(all),
    }
}

fn refusal(why: String) -> LookedUp {
    LookedUp {
        lines: vec![why],
        ..LookedUp::nothing()
    }
}

fn sum(all: &[i64]) -> LookedUp {
    let mut found = LookedUp::default();
    let total = found.noted(all.iter().sum());
    found.line(format!("Summe von {} Beträgen: {total}", all.len()));
    found
}

/// The first less every other.
fn difference(first: i64, rest: &[i64]) -> LookedUp {
    let others: i64 = rest.iter().sum();
    let mut found = LookedUp::default();
    let apart = found.noted(first - others);
    let mut line = format!("Differenz: {apart}");
    if let Some(change) = percent(first - others, others) {
        line.push_str(&format!(
            ", Veränderung {change} gegenüber dem zweiten Betrag"
        ));
    }
    found.line(line);
    found
}

fn share(part: i64, whole: i64) -> LookedUp {
    match percent(part, whole) {
        Some(share) => LookedUp {
            lines: vec![format!("Anteil: {share}")],
            ..LookedUp::default()
        },
        None => refusal("Nicht gerechnet: das Ganze ist 0,00 €.".to_owned()),
    }
}

/// Rounded half away from zero to the cent.
fn mean(all: &[i64]) -> LookedUp {
    let count = i64::try_from(all.len()).unwrap_or(i64::MAX);
    let total: i64 = all.iter().sum();
    let half = if total < 0 { -count / 2 } else { count / 2 };
    let mut found = LookedUp::default();
    let mean = found.noted((total + half) / count);
    found.line(format!("Mittelwert von {count} Beträgen: {mean}"));
    found
}
