//! The amounts of an invoice: net, tax with its rate, and gross.

use super::super::parse::{amounts, has_label, label_at, last_amount, percent};
use super::super::{Line, Normalized, Value};
use crate::money::Cents;

const NET: &[&str] = &[
    "nettobetrag",
    "summe netto",
    "gesamt netto",
    "netto",
    "exkl. mwst",
    "exkl. ust",
    "exkl. steuer",
    "total excluding tax",
];
/// "IVA" is the tax of a Spanish invoice that prints German beside it, "Tax" and "VAT" of an
/// English one.
const VAT: &[&str] = &[
    "umsatzsteuer",
    "mehrwertsteuer",
    "mwst",
    "ust",
    "iva",
    "tax",
    "vat",
    // "VAT" set twice over itself by one PDF, as its text layer gives it.
    "vavat at",
];
const GROSS: &[&str] = &[
    "rechnungsbetrag",
    "zahlbetrag",
    "gesamtbetrag",
    "gesamtsumme",
    "gesamtpreis",
    "bruttobetrag",
    "endbetrag",
    "zu zahlender betrag",
    "offener betrag",
    "zu zahlen",
    "amount due",
    "amount paid",
    "brutto",
    "gesamt",
    "summe",
    "total",
    "betrag",
];
/// Weak labels of the gross that also stand on the line of the net or the tax.
const WEAK_GROSS: &[&str] = &["gesamt", "summe", "total", "betrag"];
/// The words of a tax as a line names it: the labels of the tax and the bare word, which is no label
/// of its amount.
const TAX_WORDS: &[&str] = &[
    "umsatzsteuer",
    "mehrwertsteuer",
    "mwst",
    "ust",
    "steuer",
    "steuern",
    "iva",
    "tax",
    "vat",
    "vavat at",
];

/// A label of the gross this long is also looked for in a line whose letters a PDF spread apart.
const SPREAD_LABEL_LETTERS: usize = 10;
/// How many lines below a label its amount is looked for, and above a tax a price includes.
const LINES_NEAR: usize = 2;
/// How many rows below its head the total of a table of taxes is looked for.
const TABLE_ROWS: usize = 8;

/// The two sums of an invoice a label names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sum {
    Net,
    Gross,
}

impl Sum {
    fn field(self) -> &'static str {
        match self {
            Self::Net => "net",
            Self::Gross => "gross",
        }
    }

    fn labels(self) -> &'static [&'static str] {
        match self {
            Self::Net => NET,
            Self::Gross => GROSS,
        }
    }
}

/// How a tax word stands on its line: bare ("Umsatzsteuer 3,80 €"), or naming the value it
/// is included in ("Gesamtpreis (inkl. MwSt.)", the gross) or left out of ("exkl. Steuer", the net).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tax {
    Bare,
    Included,
    Excluded,
}

/// How each of the given tax words stands on a lowered line.
fn taxes_on(lower: &str, words: &[&str]) -> Vec<Tax> {
    words
        .iter()
        .flat_map(|word| {
            lower
                .match_indices(word)
                .filter(move |(at, _)| {
                    let after = lower[at + word.len()..].chars().next();
                    lower[..*at]
                        .chars()
                        .next_back()
                        .is_none_or(|before| !before.is_alphanumeric())
                        && after.is_none_or(|after| !after.is_alphabetic())
                })
                .map(|(at, _)| {
                    let before = lower[..at]
                        .trim_end_matches(|c: char| c.is_whitespace() || c == '(')
                        .rsplit(|c: char| c.is_whitespace() || c == '(')
                        .next()
                        .unwrap_or("")
                        .trim_end_matches('.');
                    match before {
                        "inkl" | "inklusive" | "einschließlich" | "incl" | "including" => {
                            Tax::Included
                        }
                        "exkl" | "exklusive" | "excl" | "excluding" | "ohne" => Tax::Excluded,
                        _ => Tax::Bare,
                    }
                })
        })
        .collect()
}

/// Whether a lowered line names the net or the tax, so a weak label of the gross on it is none: a
/// tax "inkl." names the gross ("Summe inkl. USt."), a bare one the tax ("Umsatzsteuer
/// (Gesamt) 3,80 €"), an "exkl." one the net.
fn names_net_or_tax(lower: &str) -> bool {
    NET.iter().any(|label| has_label(lower, label))
        || taxes_on(lower, TAX_WORDS)
            .into_iter()
            .any(|tax| tax != Tax::Included)
}

/// Whether a line names the gross by one of its labels, a weak one only where the line names
/// neither the net nor the tax.
pub(crate) fn names_gross(text: &str) -> bool {
    let lower = text.to_lowercase();
    GROSS.iter().any(|label| {
        has_label(&lower, label) && !(WEAK_GROSS.contains(label) && names_net_or_tax(&lower))
    })
}

/// An amount alone on its line, with at most its currency beside it: "4,99 €", "€ 269.00".
fn bare_amount(text: &str) -> Option<(String, Cents)> {
    let found = amounts(text);
    let [(printed, cents)] = found.as_slice() else {
        return None;
    };
    let rest = text.replace(printed.as_str(), "");
    rest.trim()
        .trim_matches(|c: char| c == '€' || c.is_whitespace())
        .trim_end_matches("EUR")
        .trim()
        .is_empty()
        .then(|| (printed.clone(), *cents))
}

/// The amount below a head of columns: "Nettowarenwert  Frachtkosten  Ust. 19,00 %
/// Rechnungsbetrag" over "67,00  0,00  12,73  79,73" gives each head the amount of its column, when
/// the row below has one amount for each head.
fn column_amount(
    lines: &[Line],
    at: usize,
    column: impl Fn(&str) -> bool,
) -> Option<(String, Cents, &Line)> {
    let heads: Vec<String> = lines[at]
        .text
        .split("  ")
        .map(|head| head.trim().to_lowercase())
        .filter(|head| !head.is_empty())
        .collect();
    if heads.len() < 2 {
        return None;
    }
    let row = below(lines, at).next()?;
    let found = amounts(&row.text);
    if found.len() != heads.len() {
        return None;
    }
    let index = heads.iter().position(|head| column(head))?;
    let (printed, cents) = found.into_iter().nth(index)?;
    Some((printed, cents, row))
}

/// The next lines of the same page that are not empty, as far as an amount is looked for.
fn below(lines: &[Line], at: usize) -> impl Iterator<Item = &Line> {
    let page = lines[at].page;
    lines[at + 1..]
        .iter()
        .filter(move |line| line.page == page && !line.text.trim().is_empty())
        .take(LINES_NEAR)
}

/// The text of a line whose letters a PDF spread apart ("B ruttobetrag Gesamt 759,96 EUR"), joined
/// to find a label in it; `None` for a line set normally.
fn spread(text: &str) -> Option<String> {
    let lone = text
        .split_whitespace()
        .filter(|word| word.chars().count() == 1 && word.chars().all(char::is_alphabetic))
        .count();
    (lone >= 1).then(|| text.split_whitespace().collect::<String>().to_lowercase())
}

/// The amounts of every line the strongest label found names, top to bottom. A label on a line of
/// its own takes the amount alone on the next line that is not empty ("Gesamtbetrag" over
/// "€ 269.00"). A gross of zero is none: "Offener Betrag: 0,00 €" of a paid invoice.
fn amounts_on(lines: &[Line], sum: Sum) -> Vec<Value> {
    sum.labels()
        .iter()
        .map(|label| {
            lines
                .iter()
                .enumerate()
                .filter(|(_, line)| {
                    let lower = line.text.to_lowercase();
                    // A long label of the gross in a line spread apart.
                    let spread_gross = sum == Sum::Gross
                        && label.len() >= SPREAD_LABEL_LETTERS
                        && !label.contains(' ')
                        && spread(&line.text).is_some_and(|tight| tight.contains(label));
                    (has_label(&lower, label) || spread_gross)
                        && !(WEAK_GROSS.contains(label) && names_net_or_tax(&lower))
                })
                .filter_map(|(at, line)| {
                    let (printed, cents, line) = match last_amount(&line.text) {
                        Some((printed, cents)) => (printed, cents, line),
                        None => below(lines, at)
                            .find_map(|next| {
                                bare_amount(&next.text)
                                    .map(|(printed, cents)| (printed, cents, next))
                            })
                            .or_else(|| column_amount(lines, at, |head| has_label(head, label)))?,
                    };
                    (sum != Sum::Gross || cents != Cents::ZERO)
                        .then(|| Value::on(sum.field(), printed, Normalized::Cents(cents), line))
                })
                .collect::<Vec<_>>()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

/// The net: the first amount its strongest label found names.
pub(super) fn net(lines: &[Line]) -> Option<Value> {
    amounts_on(lines, Sum::Net).into_iter().next()
}

/// The gross: of the lines its strongest label names, the one whose amount is another of them plus
/// the tax ("Gesamtsumme 40,00 €" over "(Netto):" and "Gesamtsumme: 47,60 €"), else the first.
/// Without a label, the price alone above "Einschließlich Mehrwertsteuer …".
pub(super) fn gross(lines: &[Line], vat: Option<Cents>) -> Option<Value> {
    let found = amounts_on(lines, Sum::Gross);
    let summed = vat.and_then(|vat| {
        found.iter().position(|candidate| {
            found.iter().any(|other| {
                other
                    .cents()
                    .and_then(|other| other.checked_add(vat))
                    .is_some_and(|sum| Some(sum) == candidate.cents())
            })
        })
    });
    match summed {
        Some(at) => found.into_iter().nth(at),
        None => found.into_iter().next(),
    }
    .or_else(|| gross_above_included_tax(lines))
}

/// A price printed alone on its line, with the tax it includes on one of the next lines: "4,99 €"
/// over "Einschließlich Mehrwertsteuer in Höhe von 19 % 0,80 €".
fn gross_above_included_tax(lines: &[Line]) -> Option<Value> {
    let at = lines.iter().position(|line| {
        let lower = line.text.to_lowercase();
        ["einschließlich", "inkl", "inklusive"]
            .iter()
            .any(|word| has_label(&lower, word))
            && ["mehrwertsteuer", "mwst", "umsatzsteuer", "ust"]
                .iter()
                .any(|word| has_label(&lower, word))
    })?;
    let line = &lines[at];
    lines[..at]
        .iter()
        .rev()
        .filter(|above| above.page == line.page && !above.text.trim().is_empty())
        .take(LINES_NEAR)
        .find_map(|above| {
            let (printed, cents) = bare_amount(&above.text)?;
            Some(Value::on("gross", printed, Normalized::Cents(cents), above))
        })
}

/// The tax and its rate from the tax's line: of the lines with a label of the tax, the first
/// whose amount stands after the label. A line that names the gross or the net ("Gesamtpreis (inkl.
/// MwSt.) EUR 900,00", "% IVA … Netto (EUR) … 300,00 EUR") is never the tax's line by its last
/// amount; another line takes it by its last amount, as "7,60 € MwSt." prints it.
pub(super) fn vat(lines: &[Line]) -> Vec<Value> {
    let found = VAT.iter().find_map(|label| {
        lines.iter().enumerate().find_map(|(at, line)| {
            let lower = line.text.to_lowercase();
            // A tax word ends where its word ends: "Tax" is no part of "Taxi".
            let named = taxes_on(&lower, &[label]);
            if named.is_empty() {
                return None;
            }
            let other = GROSS
                .iter()
                .chain(NET)
                .any(|other| has_label(&lower, other));
            if other && named.iter().all(|tax| *tax != Tax::Bare) {
                return None;
            }
            tax_after(&line.text, label)
                .or_else(|| (!other).then(|| last_amount(&line.text)).flatten())
                .map(|amount| (line, line, amount))
                .or_else(|| {
                    // A head of columns: the tax's column is the one that names its rate.
                    let names_the_rate = |head: &str| {
                        taxes_on(head, &[label]).contains(&Tax::Bare) && percent(head).is_some()
                    };
                    column_amount(lines, at, names_the_rate)
                        .map(|(printed, cents, row)| (line, row, (printed, cents)))
                })
        })
    });
    let Some((head, line, (printed, cents))) = found else {
        return Vec::new();
    };
    let mut values = Vec::new();
    if let Some((printed, rate)) = percent(&head.text) {
        values.push(Value::on(
            "vat_rate",
            printed,
            Normalized::Percent(rate),
            head,
        ));
    }
    values.push(Value::on("vat", printed, Normalized::Cents(cents), line));
    values
}

/// The tax of its line: the last amount after its label and before the label of the net or
/// of a strong gross, never the base it is reckoned of ("19 % von 1.234,56 = 234,57", "zzgl. 3,80 €
/// von 20,00 €"). "MwSt. 8,00 € (19%), Nettobetrag 42,10 €" gives 8,00.
fn tax_after(text: &str, label: &str) -> Option<(String, Cents)> {
    let lower = text.to_lowercase();
    // Lowering changes byte lengths only outside ASCII; a line where it did is read by its last amount.
    if lower.len() != text.len() {
        return None;
    }
    let at = label_at(&lower, label)? + label.len();
    let rest = &lower[at..];
    let end = NET
        .iter()
        .chain(GROSS.iter().filter(|label| !WEAK_GROSS.contains(label)))
        .filter_map(|other| label_at(rest, other))
        .min()
        .unwrap_or(rest.len());
    let part = &text[at..at + end];
    amounts(part).into_iter().rfind(|(printed, _)| {
        // The base the tax is reckoned of: "von 20,00 €", "on €11.00".
        part.find(printed.as_str()).is_none_or(|found| {
            let before = part[..found].trim_end().to_lowercase();
            let word = before.rsplit([' ', '(']).next().unwrap_or("");
            !["von", "on", "of"].contains(&word)
        })
    })
}

/// The tax table of a till receipt: a head "Steuer % Netto Steuer Brutto", a row per rate and
/// a row of the total, "Gesamtbetrag 37,00 3,10 40,10", whose three amounts are net, tax and gross
/// in the order of the head. Taken only when they add up; with a rate per row there is no one rate.
pub(super) fn tax_table(lines: &[Line]) -> Option<[Value; 3]> {
    let column = |word: &str| match word.trim_matches(|c: char| !c.is_alphanumeric()) {
        "netto" => Some("net"),
        "steuer" | "mwst" | "ust" => Some("vat"),
        "brutto" => Some("gross"),
        _ => None,
    };
    lines.iter().enumerate().find_map(|(at, head)| {
        let lower = head.text.to_lowercase();
        let named: Vec<&str> = lower.split_whitespace().filter_map(column).collect();
        if named.len() < 3 || !amounts(&head.text).is_empty() {
            return None;
        }
        let order = &named[named.len() - 3..];
        if !(order.contains(&"net") && order.contains(&"vat") && order.contains(&"gross")) {
            return None;
        }
        lines[at + 1..]
            .iter()
            .take(TABLE_ROWS)
            // The head at the foot of a page, its rows at the top of the next.
            .filter(|row| row.page == head.page || row.page == head.page + 1)
            .find_map(|row| {
                let lower = row.text.to_lowercase();
                if !["gesamtbetrag", "gesamt", "summe", "total"]
                    .iter()
                    .any(|label| lower.trim_start().starts_with(label))
                {
                    return None;
                }
                let found = amounts(&row.text);
                let [first, second, third] = found.as_slice() else {
                    return None;
                };
                let by = |field: &str| {
                    order
                        .iter()
                        .zip([first, second, third])
                        .find(|(name, _)| **name == field)
                        .map(|(_, amount)| amount)
                };
                let (net, vat, gross) = (by("net")?, by("vat")?, by("gross")?);
                (net.1.checked_add(vat.1) == Some(gross.1)).then(|| {
                    [("net", net), ("vat", vat), ("gross", gross)].map(
                        |(field, (printed, cents))| {
                            Value::on(field, printed.clone(), Normalized::Cents(*cents), row)
                        },
                    )
                })
            })
    })
}
