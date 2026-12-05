//! The code reader of invoices (FA-16): values from their labelled lines, as printed.

use super::parse::{
    after_label, amounts, first_date, has_label, iban, label_at, last_amount, percent,
};
use super::{Input, Line, Normalized, Reader, Value};
use crate::money::Cents;

/// Labels of each field, the stronger first. Lower case, compared with the lowered line.
const NUMBER: &[&str] = &[
    "rechnungsnummer",
    "rechnungsnr",
    "rechnung nr",
    "rechnungs-nr",
    "invoice number",
    "invoice no",
];
/// "Datum" comes last and only at the start of a word, so the "Geburtsdatum" of a dental invoice
/// is never read as its date (seen in the owner's invoices on 2026-11-25).
const DATE: &[&str] = &[
    "rechnungsdatum",
    "rechnung vom",
    "datum der rechnung",
    "belegdatum",
    "invoice date",
    "date of issue",
    "date paid",
    "datum",
    "buchungsdatum",
];
const DUE: &[&str] = &[
    "zahlbar bis",
    "fällig am",
    "fällig bis",
    "zahlungsziel",
    "due date",
    "zahlbar am",
];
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
/// "IVA" is the tax of a Spanish invoice that prints German beside it (#153), "Tax" and "VAT" of an
/// English one (#155).
const VAT: &[&str] = &[
    "umsatzsteuer",
    "mehrwertsteuer",
    "mwst",
    "ust",
    "iva",
    "tax",
    "vat",
    // "VAT" set twice over itself by one PDF, as its text layer gives it (#155).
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
/// The words of a tax, as a line names it.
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

/// How a tax word stands on its line (#153): bare ("Umsatzsteuer 3,80 €"), or naming the value it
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
/// tax "inkl." names the gross ("Summe inkl. USt.", #153), a bare one the tax ("Umsatzsteuer
/// (Gesamt) 3,80 €", #152), an "exkl." one the net.
fn names_net_or_tax(lower: &str) -> bool {
    NET.iter().any(|label| has_label(lower, label))
        || taxes_on(lower, TAX_WORDS)
            .into_iter()
            .any(|tax| tax != Tax::Included)
}

/// Whether a line names the gross by one of its labels (#153), a weak one only where the line names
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

/// The amount below a head of columns (#155): "Nettowarenwert  Frachtkosten  Ust. 19,00 %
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

/// The next two lines of the same page that are not empty.
fn below(lines: &[Line], at: usize) -> impl Iterator<Item = &Line> {
    let page = lines[at].page;
    lines[at + 1..]
        .iter()
        .filter(move |line| line.page == page && !line.text.trim().is_empty())
        .take(2)
}

/// The text of a line whose letters a PDF spread apart ("B ruttobetrag Gesamt 759,96 EUR"), joined
/// to find a label in it (#113); `None` for a line set normally.
fn spread(text: &str) -> Option<String> {
    let lone = text
        .split_whitespace()
        .filter(|word| word.chars().count() == 1 && word.chars().all(char::is_alphabetic))
        .count();
    (lone >= 1).then(|| text.split_whitespace().collect::<String>().to_lowercase())
}

pub struct InvoiceCode;

/// The amounts of every line the strongest label found names, top to bottom. A label on a line of
/// its own takes the amount alone on the next line that is not empty ("Gesamtbetrag" over
/// "€ 269.00", #153). A gross of zero is none: "Offener Betrag: 0,00 €" of a paid invoice.
fn amounts_on(lines: &[Line], labels: &[&str], field: &'static str) -> Vec<Value> {
    labels
        .iter()
        .map(|label| {
            lines
                .iter()
                .enumerate()
                .filter(|(_, line)| {
                    let lower = line.text.to_lowercase();
                    // A long label of the gross in a line spread apart (#113).
                    let spread_gross = field == "gross"
                        && label.len() >= 10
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
                    (field != "gross" || cents != Cents::ZERO)
                        .then(|| Value::on(field, printed, Normalized::Cents(cents), line))
                })
                .collect::<Vec<_>>()
        })
        .find(|found| !found.is_empty())
        .unwrap_or_default()
}

fn amount_on(lines: &[Line], labels: &[&str], field: &'static str) -> Option<Value> {
    amounts_on(lines, labels, field).into_iter().next()
}

fn cents_of(value: &Value) -> Option<Cents> {
    match value.value {
        Normalized::Cents(cents) => Some(cents),
        _ => None,
    }
}

/// The gross: of the lines its strongest label names, the one whose amount is another of them plus
/// the tax ("Gesamtsumme 40,00 €" over "(Netto):" and "Gesamtsumme: 47,60 €", #152), else the first.
/// Without a label, the price alone above "Einschließlich Mehrwertsteuer …".
fn gross(lines: &[Line], vat: Option<Cents>) -> Option<Value> {
    let found = amounts_on(lines, GROSS, "gross");
    let summed = vat.and_then(|vat| {
        found.iter().position(|candidate| {
            found.iter().any(|other| {
                cents_of(other)
                    .and_then(|other| other.checked_add(vat))
                    .is_some_and(|sum| Some(sum) == cents_of(candidate))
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
/// over "Einschließlich Mehrwertsteuer in Höhe von 19 % 0,80 €" (#152).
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
        .take(2)
        .find_map(|above| {
            let (printed, cents) = bare_amount(&above.text)?;
            Some(Value::on("gross", printed, Normalized::Cents(cents), above))
        })
}

/// The date of the line with the label, else, when the label stands alone there, of the next line
/// or of a date alone on one of the three lines below: a table of two columns breaks
/// "Rechnungsdatum /Lieferdatum 05 Oktober 2026" after its first word (#103), a head of a letter
/// puts "Datum" over a column whose date stands two lines further down (#118).
pub(super) fn date_on(lines: &[Line], labels: &[&str], field: &'static str) -> Option<Value> {
    labels.iter().find_map(|label| {
        lines.iter().enumerate().find_map(|(at, line)| {
            if !has_label(&line.text.to_lowercase(), label) {
                return None;
            }
            let on = |line: &Line| {
                first_date(&line.text)
                    .map(|(printed, date)| Value::on(field, printed, Normalized::Date(date), line))
            };
            on(line).or_else(|| {
                let alone = line.text.trim().to_lowercase().trim_end_matches(':').trim() == *label;
                if !alone {
                    return None;
                }
                let below: Vec<&Line> = lines[at + 1..]
                    .iter()
                    .take(3)
                    .filter(|next| next.page == line.page)
                    .collect();
                below.first().and_then(|next| on(next)).or_else(|| {
                    below.iter().find_map(|next| {
                        // A symbol a PDF set before the date ("\u{f02e} 02.03.2026") is no part of it.
                        let text = next.text.trim_matches(|c: char| !c.is_alphanumeric());
                        first_date(text)
                            .filter(|(printed, _)| printed.len() == text.len())
                            .and_then(|_| on(next))
                    })
                })
            })
        })
    })
}

/// Amazon's order number, "302-1234567-1234567", as its invoice and the bank's purpose print it.
static AMAZON_ORDER: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"\b\d{3}-\d{7}-\d{7}\b").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// Whether a token can be an order number: long enough, with a digit, and not a date as a whole.
fn is_order(token: &str) -> bool {
    token.len() >= 5
        && token.chars().any(|c| c.is_ascii_digit())
        && first_date(token).is_none_or(|(printed, _)| printed.len() != token.len())
}

/// The value under a label of a head line (#168): "Rechnungsdatum Bestellnummer Bestelldatum Zahlungsmittel" with
/// the values on the line under it, each word of the head over its value. A head is a few capitalised words
/// without a digit, so a sentence that names the label is none. `None` when the two lines do not have the same
/// number of words: then nothing says which value stands under which label.
fn under_head<'a>(lines: &'a [Line], at: usize, label: &str) -> Option<(&'a str, &'a Line)> {
    let head = lines.get(at)?;
    let words: Vec<&str> = head.text.split_whitespace().collect();
    if words.len() > 6
        || !words.iter().all(|word| {
            word.chars().next().is_some_and(char::is_uppercase)
                && !word.chars().any(|c| c.is_ascii_digit())
        })
    {
        return None;
    }
    let column = words
        .iter()
        .position(|word| word.to_lowercase().starts_with(label))?;
    let under = lines[at + 1..]
        .iter()
        .find(|next| !next.text.trim().is_empty())
        .filter(|next| next.page == head.page)?;
    let values: Vec<&str> = under.text.split_whitespace().collect();
    (values.len() == words.len()).then(|| (values[column], under))
}

/// The order number of an invoice (#32): Amazon's form wherever it stands, else the token after
/// "Bestellnummer" or "Bestellnr.", else the one under that label of a head line (#168). It finds the order mail
/// of the invoice and the booking that names it.
pub fn order_number(lines: &[Line]) -> Option<Value> {
    lines
        .iter()
        .find_map(|line| {
            let found = AMAZON_ORDER.find(&line.text)?;
            Some(Value::on(
                "order_number",
                found.as_str(),
                Normalized::Text(found.as_str().to_owned()),
                line,
            ))
        })
        .or_else(|| {
            ["bestellnummer", "bestellnr"].iter().find_map(|label| {
                lines.iter().enumerate().find_map(|(at, line)| {
                    let rest = after_label(&line.text, label)?;
                    let beside = rest
                        .split_whitespace()
                        .next()
                        .map(|token| token.trim_end_matches([',', ';', '.']))
                        .filter(|token| {
                            token.len() >= 5 && token.chars().any(|c| c.is_ascii_digit())
                        })
                        .map(|token| (token, line));
                    let (token, on) = beside.or_else(|| {
                        under_head(lines, at, label)
                            .map(|(token, under)| (token.trim_end_matches([',', ';', '.']), under))
                            .filter(|(token, _)| is_order(token))
                    })?;
                    Some(Value::on(
                        "order_number",
                        token,
                        Normalized::Text(token.to_owned()),
                        on,
                    ))
                })
            })
        })
}

/// The field of the day an invoice says it was ordered on (#168).
pub const ORDER_DATE: &str = "order_date";

/// The day of the order an invoice names (#168): the date after "Bestelldatum" on its line, else the one under
/// that label of a head line. A card is charged at the order, so its settlement can lie before the invoice.
pub fn order_date(lines: &[Line]) -> Option<Value> {
    ["bestelldatum", "bestellt am", "order date"]
        .iter()
        .find_map(|label| {
            lines.iter().enumerate().find_map(|(at, line)| {
                if !has_label(&line.text.to_lowercase(), label) {
                    return None;
                }
                let beside = after_label(&line.text, label)
                    .and_then(first_date)
                    .map(|found| (found, line));
                let ((printed, date), on) = beside.or_else(|| {
                    let (token, under) = under_head(lines, at, label)?;
                    first_date(token).map(|found| (found, under))
                })?;
                Some(Value::on(ORDER_DATE, printed, Normalized::Date(date), on))
            })
        })
}

fn invoice_number(lines: &[Line]) -> Option<Value> {
    NUMBER.iter().find_map(|label| {
        lines.iter().find_map(|line| {
            let rest = after_label(&line.text, label)?;
            let token = rest.split_whitespace().next()?.trim_end_matches([',', ';']);
            token.chars().any(|c| c.is_ascii_digit()).then(|| {
                Value::on(
                    "invoice_number",
                    token,
                    Normalized::Text(token.to_owned()),
                    line,
                )
            })
        })
    })
}

/// The tax and its rate from the tax's line (#153): of the lines with a label of the tax, the first
/// whose amount stands after the label. A line that names the gross or the net ("Gesamtpreis (inkl.
/// MwSt.) EUR 900,00", "% IVA … Netto (EUR) … 300,00 EUR") is never the tax's line by its last
/// amount; another line takes it by its last amount, as "7,60 € MwSt." prints it.
fn vat(lines: &[Line]) -> Vec<Value> {
    let found = VAT.iter().find_map(|label| {
        lines.iter().enumerate().find_map(|(at, line)| {
            let lower = line.text.to_lowercase();
            // A tax word ends where its word ends: "Tax" is no part of "Taxi" (#155).
            if taxes_on(&lower, &[label]).is_empty() {
                return None;
            }
            let other = GROSS
                .iter()
                .chain(NET)
                .any(|other| has_label(&lower, other));
            if other
                && taxes_on(&lower, &[label])
                    .iter()
                    .all(|tax| *tax != Tax::Bare)
            {
                return None;
            }
            tax_after(&line.text, label)
                .or_else(|| (!other).then(|| last_amount(&line.text)).flatten())
                .map(|amount| (line, line, amount))
                .or_else(|| {
                    // A head of columns: the tax's column is the one that names its rate (#155).
                    let named = |head: &str| {
                        taxes_on(head, &[label]).contains(&Tax::Bare) && percent(head).is_some()
                    };
                    column_amount(lines, at, named)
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

/// The tax of its line (#152): the last amount after its label and before the label of the net or
/// of a strong gross, never the base it is reckoned of ("19 % von 1.234,56 = 234,57", "zzgl. 3,80 €
/// von 20,00 €"). "MwSt. 8,00 € (19%), Nettobetrag 42,10 €" gives 8,00.
fn tax_after(text: &str, label: &str) -> Option<(String, Cents)> {
    let lower = text.to_lowercase();
    // Lowering changes byte lengths only outside ASCII; a line where it did keeps the old reading.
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
    let base = amounts(part)
        .into_iter()
        .filter(|(printed, _)| {
            // The base the tax is reckoned of: "von 20,00 €", "on €11.00" (#155).
            part.find(printed.as_str()).is_none_or(|found| {
                let before = part[..found].trim_end().to_lowercase();
                let word = before.rsplit([' ', '(']).next().unwrap_or("");
                !["von", "on", "of"].contains(&word)
            })
        })
        .collect::<Vec<_>>();
    base.into_iter().next_back()
}

/// The tax table of a till receipt (#152): a head "Steuer % Netto Steuer Brutto", a row per rate and
/// a row of the total, "Gesamtbetrag 37,00 3,10 40,10", whose three amounts are net, tax and gross
/// in the order of the head. Taken only when they add up; with a rate per row there is no one rate.
fn tax_table(lines: &[Line]) -> Option<[Value; 3]> {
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
            .take(8)
            // The head at the foot of a page, its rows at the top of the next (#153).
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
                let [a, b, c] = found.as_slice() else {
                    return None;
                };
                let by = |field: &str| {
                    order
                        .iter()
                        .zip([a, b, c])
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

/// Who sold names the sender of a marketplace invoice: the seller invoices, the marketplace only
/// sells on its behalf (#103).
const SELLER: &[&str] = &["verkauft von", "sold by"];
/// Who the money goes to, in the bank details of an invoice: the firm that wrote it (#118). Only a
/// name with a legal form, never the owner's.
const PAYEE: &[&str] = &["empfänger:", "zahlungsempfänger:", "kontoinhaber:"];

/// Who declares the tax invoices, when no seller is named (#103).
const INVOICER: &[&str] = &["umsatzsteuer erklärt durch"];

/// The name after a label at the start of a line, or in the next line when the label heads a block
/// of an address.
fn named_after<'a>(lines: &'a [Line], labels: &[&str]) -> Option<(&'a str, &'a Line)> {
    lines.iter().enumerate().find_map(|(index, line)| {
        let lower = line.text.trim().to_lowercase();
        let label = labels.iter().find(|label| lower.starts_with(*label))?;
        let rest = after_label(&line.text, label)?;
        if rest.is_empty() {
            let next = lines.get(index + 1).filter(|next| next.page == line.page)?;
            return super::could_be_a_name(&next.text).then(|| (next.text.trim(), next));
        }
        super::could_be_a_name(rest).then_some((rest, line))
    })
}

/// The seller of an English invoice that sets its name beside the customer's column: "Beispiel PBC
/// Bill to" (#155).
fn billed_by(lines: &[Line]) -> Option<(&str, &Line)> {
    lines.iter().find_map(|line| {
        let text = line.text.trim();
        let name = text
            .get(..text.len().checked_sub(" bill to".len())?)
            .filter(|_| text.to_lowercase().ends_with(" bill to"))?
            .trim();
        super::could_be_a_name(name).then_some((name, line))
    })
}

/// The seller of "Verkauft von", else who declares the tax, else the first line of the first page
/// that is no label, no date and no amount: on a letter the name of the sender stands at the top.
/// The model reads it where this guess is wrong.
fn sender(lines: &[Line], own: &[String]) -> Option<Value> {
    // A mail kept as its text names its sender in its "Von:" line, never in its head (#154).
    let from = super::mail_sender(lines);
    let head = match &from {
        Some((name, line)) => Some((name.as_str(), *line)),
        None if super::mail_head(lines) > 0 => None,
        None => super::head_line(lines, &["rechnung", "invoice", "receipt", "factura"], own)
            .map(|line| (line.text.trim(), line)),
    };
    // A firm at the top is the sender; else the firm the money goes to, before a line that only
    // could be a name (#118).
    let firm_at_head =
        head.filter(|(name, _)| super::name::has_legal_form(&super::name::clean(name)));
    let named = named_after(lines, SELLER)
        .or_else(|| named_after(lines, INVOICER))
        .or_else(|| billed_by(lines))
        .or(firm_at_head)
        .or_else(|| {
            named_after(lines, PAYEE).filter(|(name, _)| super::name::has_legal_form(name))
        });
    if named.is_none()
        && from.is_none()
        && let Some(value) = firm_of_addresses(lines, head.map(|(name, _)| name), own)
    {
        return Some(value);
    }
    named.or(head).map(|(name, line)| {
        let name = super::name::clean(name);
        Value::on("sender", name.clone(), Normalized::Text(name), line)
    })
}

/// The sender of a document that names its firm only in its web and mail address (#158): taken
/// when nothing names a firm and the line at the top is no name of it, never the owner.
fn firm_of_addresses(lines: &[Line], head: Option<&str>, own: &[String]) -> Option<Value> {
    let (firm, at) = super::name::firm_of_web(lines.iter().map(|line| line.text.as_str()))?;
    if head.is_some_and(|head| super::name::names_the_firm(head, &firm))
        || own
            .iter()
            .any(|name| super::name::names_the_firm(name, &firm))
    {
        return None;
    }
    let line = lines.get(at)?;
    Some(Value::on(
        "sender",
        firm.clone(),
        Normalized::Text(firm),
        line,
    ))
}

/// The head of the table of items: a word that names the item and one of a column of quantity or
/// price.
const ITEM_HEAD: &[&str] = &[
    "beschreibung",
    "bezeichnung",
    "artikelbezeichnung",
    "artikel",
];
const ITEM_COLUMNS: &[&str] = &[
    "menge",
    "anzahl",
    "stückpreis",
    "einzelpreis",
    "preis",
    "betrag",
    "zwischensumme",
];
/// Lines below the head that are no item: the table had none.
const NO_ITEM: &[&str] = &[
    "versand",
    "gesamt",
    "summe",
    "zwischensumme",
    "netto",
    "rabatt",
];
/// The longest topic a name takes from an item.
const ITEM_LENGTH: usize = 40;

/// The first item of the table of an invoice (#103), the topic of its name: what was bought.
fn item(lines: &[Line]) -> Option<Value> {
    let head = lines.iter().position(|line| {
        let lower = line.text.to_lowercase();
        ITEM_HEAD.iter().any(|word| has_label(&lower, word))
            && ITEM_COLUMNS.iter().any(|word| has_label(&lower, word))
    })?;
    // A head broken over two lines goes on with column words and without an amount.
    let line = lines[head + 1..]
        .iter()
        .take_while(|line| line.page == lines[head].page)
        .find(|line| {
            let lower = line.text.to_lowercase();
            line.text.chars().filter(|c| c.is_alphabetic()).count() >= 3
                && !line.text.trim_start().starts_with('(')
                && !(ITEM_COLUMNS.iter().any(|word| has_label(&lower, word))
                    && last_amount(&line.text).is_none())
        })?;
    let lower = line.text.to_lowercase();
    if NO_ITEM.iter().any(|word| has_label(&lower, word)) {
        return None;
    }
    let short = shortened(&line.text)?;
    Some(Value::on(
        "item",
        short.clone(),
        Normalized::Text(short),
        line,
    ))
}

/// An item shortened to what names it: up to its first "," or "|", before its amounts, without a
/// number of its position or its quantity, at most `ITEM_LENGTH` characters at a word.
fn shortened(text: &str) -> Option<String> {
    // Before the amounts first, since an amount carries a comma of its own.
    let mut cut = text;
    if let Some(at) = amounts(cut)
        .first()
        .and_then(|(printed, _)| cut.find(printed.as_str()))
    {
        cut = &cut[..at];
    }
    let cut = cut.split([',', '|']).next().unwrap_or(cut);
    let is_count = |word: &&str| {
        word.trim_end_matches(['.', 'x', '×'])
            .chars()
            .all(|c| c.is_ascii_digit())
    };
    let mut words: Vec<&str> = cut.split_whitespace().collect();
    while words.first().is_some_and(is_count) {
        words.remove(0);
    }
    while words
        .last()
        .is_some_and(|word| is_count(word) || *word == "€")
    {
        words.pop();
    }
    let mut short = String::new();
    for word in words {
        let longer = if short.is_empty() {
            word.to_owned()
        } else {
            format!("{short} {word}")
        };
        if longer.chars().count() > ITEM_LENGTH {
            if short.is_empty() {
                short = word.chars().take(ITEM_LENGTH).collect();
            }
            break;
        }
        short = longer;
    }
    (short.chars().filter(|c| c.is_alphabetic()).count() >= 3).then_some(short)
}

fn iban_of(lines: &[Line]) -> Option<Value> {
    lines.iter().find_map(|line| {
        let found = iban(&line.text)?;
        let compact: String = found.chars().filter(|c| !c.is_whitespace()).collect();
        Some(Value::on("iban", found, Normalized::Text(compact), line))
    })
}

impl Reader for InvoiceCode {
    fn name(&self) -> String {
        format!("code:{}", super::READERS_VERSION)
    }

    fn read(&self, input: &Input) -> Vec<Value> {
        let lines = &input.lines;
        // A till receipt's table of taxes gives net, tax and gross at once (#152).
        let (net, tax, table_gross) = match tax_table(lines) {
            Some([net, vat, gross]) => (Some(net), vec![vat], Some(gross)),
            None => (amount_on(lines, NET, "net"), vat(lines), None),
        };
        let tax_cents = tax
            .iter()
            .find(|value| value.field == "vat")
            .and_then(cents_of);
        let gross = gross(lines, tax_cents).or(table_gross);
        let mut values: Vec<Value> = [
            invoice_number(lines),
            date_on(lines, DATE, "invoice_date"),
            date_on(lines, DUE, "due_date"),
            net,
            gross,
            iban_of(lines),
            sender(lines, &input.own),
            order_number(lines),
            // The day of the order (#168): a card is charged then, before the invoice is written.
            order_date(lines),
            item(lines),
            // How it says it was paid, and whether it is a credit note (#167): by its words, never by the model.
            super::means::paid_with(lines),
            super::means::credit_note(lines),
        ]
        .into_iter()
        .flatten()
        .collect();
        values.extend(tax);
        values
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::Kind;
    use crate::money::Cents;
    use jiff::civil::date;

    fn input(texts: &[&str]) -> Input {
        let lines = texts
            .iter()
            .enumerate()
            .map(|(index, text)| Line {
                page: 1,
                text: (*text).into(),
                left: 60.0,
                bottom: 700.0 - 20.0 * index as f64,
                right: 400.0,
                top: 711.0 - 20.0 * index as f64,
            })
            .collect();
        Input {
            kind: Kind::Invoice,
            lines,
            e_invoice: None,
            known: Vec::new(),
            own: Vec::new(),
        }
    }

    fn value<'a>(values: &'a [Value], field: &str) -> Option<&'a Normalized> {
        values
            .iter()
            .find(|value| value.field == field)
            .map(|value| &value.value)
    }

    #[test]
    fn reads_an_invoice_from_its_labelled_lines() {
        let values = InvoiceCode.read(&input(&[
            "Beispiel Stadtwerke GmbH",
            "Beispielweg 1, 12345 Musterstadt",
            "Rechnung",
            "Rechnungsnummer R-2026-0042",
            "Rechnungsdatum 20.11.2026",
            "Nettobetrag 1.234,56",
            "Umsatzsteuer 19 % 234,57",
            "Rechnungsbetrag 1.469,13",
            "Zahlbar bis 04.12.2026",
            "Musterbank, IBAN DE89 3704 0044 0532 0130 00",
        ]));
        assert_eq!(
            value(&values, "sender"),
            Some(&Normalized::Text("Beispiel Stadtwerke GmbH".into()))
        );
        assert_eq!(
            value(&values, "invoice_number"),
            Some(&Normalized::Text("R-2026-0042".into()))
        );
        assert_eq!(
            value(&values, "invoice_date"),
            Some(&Normalized::Date(date(2026, 11, 20)))
        );
        assert_eq!(
            value(&values, "due_date"),
            Some(&Normalized::Date(date(2026, 12, 4)))
        );
        assert_eq!(
            value(&values, "net"),
            Some(&Normalized::Cents(Cents::new(123_456)))
        );
        assert_eq!(value(&values, "vat_rate"), Some(&Normalized::Percent(19)));
        assert_eq!(
            value(&values, "vat"),
            Some(&Normalized::Cents(Cents::new(23_457)))
        );
        assert_eq!(
            value(&values, "gross"),
            Some(&Normalized::Cents(Cents::new(146_913)))
        );
        assert_eq!(
            value(&values, "iban"),
            Some(&Normalized::Text("DE89370400440532013000".into()))
        );
        let gross = values.iter().find(|value| value.field == "gross").unwrap();
        assert_eq!(gross.printed, "1.469,13");
        assert_eq!(
            gross.line.as_ref().map(|line| line.text.as_str()),
            Some("Rechnungsbetrag 1.469,13")
        );
    }

    #[test]
    fn the_labels_seen_on_real_invoices_are_read() {
        let values = InvoiceCode.read(&input(&[
            "Zahnarztpraxis Beispiel",
            "Geburtsdatum 01.01.1990",
            "Rechnung vom 03.03.2025",
            "Gesamt netto 84,03",
            "Zahlbetrag 100,00",
        ]));
        assert_eq!(
            value(&values, "invoice_date"),
            Some(&Normalized::Date(date(2025, 3, 3)))
        );
        assert_eq!(
            value(&values, "gross"),
            Some(&Normalized::Cents(Cents::new(10_000)))
        );
        let weak = InvoiceCode.read(&input(&["Shop", "Gesamt netto 84,03", "Gesamt 100,00"]));
        assert_eq!(
            value(&weak, "gross"),
            Some(&Normalized::Cents(Cents::new(10_000))),
            "a weak label skips the line of the net"
        );
    }

    /// An invented invoice in the layout of a marketplace (#103), sold by `seller`.
    fn marketplace(seller: &str) -> Vec<String> {
        [
            "Rechnung",
            "Zahlungsreferenznummer 1ABCDEF2GHIJK3LM",
            &format!("Verkauft von {seller}"),
            "Rechnungsdatum /Lieferdatum 10.11.2026",
            "Rechnungsnummer DE6ABCDEFGH",
            "Zahlbetrag 169,99 €",
            "Umsatzsteuer erklärt durch Beispiel Marktplatz S.à r.l.",
            "USt-IDNr. LU00000000",
            "Rechnungsadresse",
            "Erika Beispiel",
            "Lieferadresse",
            "Erika Beispiel",
            "Verkauft von",
            seller,
            "Bestellinformationen",
            "Bestelldatum 09.11.2026",
            "Bestellnummer 306-0000000-0000000",
            "Rechnungsdetails",
            "Beschreibung Menge Stückpreis (ohne USt.) USt. % Stückpreis (inkl. USt.) Zwischensumme",
            "(inkl. USt.)",
            "Beispiel Grafikkarte 16 GB, PCIe 5.0 | B0ABCDEFGH 1 142,85 € 19% 169,99 € 169,99 €",
            "Versandkosten 0,00 € 0,00 €",
            "Gesamtpreis 169,99 €",
            "Beispiel Marktplatz S.à r.l. - 1 Beispielallee, L-0000 Beispielstadt",
        ]
        .iter()
        .map(|text| (*text).to_owned())
        .collect()
    }

    fn read_marketplace(seller: &str) -> Vec<Value> {
        let texts = marketplace(seller);
        InvoiceCode.read(&input(
            &texts.iter().map(String::as_str).collect::<Vec<_>>(),
        ))
    }

    #[test]
    fn a_marketplace_invoice_is_sent_by_its_seller_never_by_a_reference() {
        for seller in ["Beispiel Händler GmbH", "Beispiel Marktplatz S.à r.l."] {
            let values = read_marketplace(seller);
            assert_eq!(
                value(&values, "sender"),
                Some(&Normalized::Text(seller.into())),
                "{seller}"
            );
            assert_eq!(
                value(&values, "invoice_number"),
                Some(&Normalized::Text("DE6ABCDEFGH".into()))
            );
            assert_eq!(
                value(&values, "gross"),
                Some(&Normalized::Cents(Cents::new(16_999)))
            );
            assert_eq!(
                value(&values, "invoice_date"),
                Some(&Normalized::Date(date(2026, 11, 10)))
            );
            assert_eq!(
                value(&values, "item"),
                Some(&Normalized::Text("Beispiel Grafikkarte 16 GB".into()))
            );
        }
    }

    #[test]
    fn who_declares_the_tax_invoices_when_no_seller_is_named_and_a_block_names_it_below() {
        let declared = InvoiceCode.read(&input(&[
            "Rechnung",
            "Zahlungsreferenznummer 1ABCDEF2GHIJK3LM",
            "Rechnungsnummer DE6ABCDEFGH",
            "Umsatzsteuer erklärt durch Beispiel Marktplatz S.à r.l.",
        ]));
        assert_eq!(
            value(&declared, "sender"),
            Some(&Normalized::Text("Beispiel Marktplatz S.à r.l.".into()))
        );
        let block = InvoiceCode.read(&input(&[
            "Kundennummer: 4711",
            "Verkauft von",
            "Beispiel Händler GmbH",
        ]));
        assert_eq!(
            value(&block, "sender"),
            Some(&Normalized::Text("Beispiel Händler GmbH".into()))
        );
        let labels = InvoiceCode.read(&input(&[
            "Zahlungsreferenznummer 1ABCDEF2GHIJK3LM",
            "Kundennummer: 4711",
            "USt-IDNr. DE000000000",
            "Muster Versand GmbH",
        ]));
        assert_eq!(
            value(&labels, "sender"),
            Some(&Normalized::Text("Muster Versand GmbH".into())),
            "a label with a code is never the sender"
        );
    }

    #[test]
    fn an_ordinary_invoice_keeps_its_first_line_as_sender_and_its_table_gives_the_item() {
        let values = InvoiceCode.read(&input(&[
            "Beispiel Haustechnik GmbH",
            "Beispielweg 1, 12345 Musterstadt",
            "Rechnung",
            "Rechnungsnummer R-2026-0042",
            "Pos. Bezeichnung Menge Einzelpreis Gesamt",
            "1 Wartung der Heizung 1 120,00 120,00",
            "Gesamtbetrag 142,80",
        ]));
        assert_eq!(
            value(&values, "sender"),
            Some(&Normalized::Text("Beispiel Haustechnik GmbH".into()))
        );
        assert_eq!(
            value(&values, "item"),
            Some(&Normalized::Text("Wartung der Heizung".into()))
        );
        let no_table = InvoiceCode.read(&input(&[
            "Beispiel Stadtwerke GmbH",
            "Rechnungsnummer R-1",
            "Rechnungsbetrag 11,90",
        ]));
        assert_eq!(value(&no_table, "item"), None);
        let no_item = InvoiceCode.read(&input(&[
            "Muster Shop",
            "Beschreibung Menge Preis",
            "Versandkosten 4,90",
        ]));
        assert_eq!(value(&no_item, "item"), None, "shipping is no item");
    }

    /// Invented heads in the shapes found on the owner's archive (#110), each with the sender a
    /// person would name.
    #[test]
    fn a_sender_is_named_as_a_person_would() {
        let sender = |texts: &[&str]| -> Option<String> {
            let mut texts = texts.to_vec();
            texts.extend(["Rechnungsnummer R-1", "Rechnungsbetrag 11,90"]);
            value(&InvoiceCode.read(&input(&texts)), "sender").map(Normalized::stored)
        };
        assert_eq!(
            sender(&["Beispiel Dental AG  T +49 40 000000-000  service@example.com"]).as_deref(),
            Some("Beispiel Dental AG"),
            "contact data glued to the name"
        );
        assert_eq!(
            sender(&[
                "M MS  E -Com merce  G mbH  M ed i a -Bei spi el -Str.  1  85046  I ng ol stadt"
            ])
            .as_deref(),
            Some("MMS E-Commerce GmbH"),
            "letters spaced apart by the text layer"
        );
        assert_eq!(
            sender(&["BEISPIEL Reisen GmbH · 60424 Frankfurt/Main Seite 1 von 5"]).as_deref(),
            Some("BEISPIEL Reisen GmbH"),
            "an address and a page glued on"
        );
        assert_eq!(
            sender(&[
                "Herrn",
                "Max Mustermann",
                "Musterweg 1",
                "12345 Musterstadt",
                "Beispiel Versand GmbH",
            ])
            .as_deref(),
            Some("Beispiel Versand GmbH"),
            "a salutation, the recipient below it and an address are no sender"
        );
        assert_eq!(
            sender(&["Ausgabenbeleg", "Muster Kiosk"]).as_deref(),
            Some("Muster Kiosk"),
            "a title is no sender"
        );
        assert_eq!(
            sender(&[
                "Kontoinhaber  Erika Musterfrau  Abgefragt von  Erika Musterfrau",
                "Beispielbank eG",
            ])
            .as_deref(),
            Some("Beispielbank eG"),
            "a label of the owner is no sender"
        );
        assert_eq!(
            sender(&[
                "Beispiel Haustechnik GmbH",
                "Beispielweg 1, 12345 Musterstadt"
            ])
            .as_deref(),
            Some("Beispiel Haustechnik GmbH"),
            "an ordinary sender stays"
        );
    }

    #[test]
    fn an_item_is_cut_to_what_names_it() {
        assert_eq!(
            shortened("Beispiel Kabel 2 m 3 9,99 € 19% 29,97 €").as_deref(),
            Some("Beispiel Kabel 2 m")
        );
        assert_eq!(
            shortened("Beispiel Monitor 27 Zoll mit sehr langem Namen der weitergeht | B0X")
                .as_deref(),
            Some("Beispiel Monitor 27 Zoll mit sehr langem")
        );
        assert_eq!(shortened("1 12,00"), None);
    }

    #[test]
    fn the_stronger_label_wins_and_missing_fields_stay_empty() {
        let values = InvoiceCode.read(&input(&[
            "Muster Shop",
            "Gesamt 10,00",
            "Rechnungsbetrag 11,90",
        ]));
        assert_eq!(
            value(&values, "gross"),
            Some(&Normalized::Cents(Cents::new(1_190)))
        );
        assert_eq!(value(&values, "invoice_number"), None);
        assert_eq!(value(&values, "vat"), None);
    }

    #[test]
    fn a_date_whose_label_stands_alone_is_on_the_next_line() {
        // Invented, in the shape of a table of two columns broken after its label (#103).
        let values = InvoiceCode.read(&input(&[
            "Rechnung",
            "Verkauft von  Beispiel Händler GmbH",
            "Rechnungsdatum",
            "/Lieferdatum  05 Oktober 2026",
            "Zahlbetrag  19,99 €",
        ]));
        assert_eq!(
            value(&values, "invoice_date"),
            Some(&Normalized::Date(jiff::civil::date(2026, 10, 5)))
        );
        let none = InvoiceCode.read(&input(&[
            "Rechnungsdatum siehe unten",
            "Lieferung am 05.10.2026",
        ]));
        assert_eq!(
            value(&none, "invoice_date"),
            None,
            "only a label that stands alone looks further"
        );
    }

    #[test]
    fn a_gross_whose_label_the_pdf_spread_apart_is_read_and_a_bare_betrag_is_the_last_resort() {
        // Invented, in the shapes of #113.
        let values = InvoiceCode.read(&input(&[
            "Beispiel Markt GmbH",
            "Steuersatz  N ettobetrag  Steuerbetrag  B ruttobetrag Gesamt  759,96 EUR",
        ]));
        assert_eq!(
            value(&values, "gross"),
            Some(&Normalized::Cents(crate::money::Cents::new(75_996)))
        );
        assert_eq!(
            value(&values, "net"),
            None,
            "never the net from a spread line"
        );
        let receipt = InvoiceCode.read(&input(&[
            "Beispielbank",
            "Auftragsart  Überweisung",
            "Betrag  313,83 EUR",
        ]));
        assert_eq!(
            value(&receipt, "gross"),
            Some(&Normalized::Cents(crate::money::Cents::new(31_383)))
        );
    }
    fn cents(values: &[Value], field: &str) -> Option<i64> {
        match value(values, field) {
            Some(Normalized::Cents(cents)) => Some(cents.value()),
            _ => None,
        }
    }

    #[test]
    fn a_gross_label_split_over_two_lines_takes_the_amount_that_holds_the_tax() {
        // Invented, in the shape of a shop's mail of 2026-12-02 (#152).
        let values = InvoiceCode.read(&input(&[
            "Beispiel Hofladen GmbH",
            "Gewählte Zahlungsart: PayPal Gesamtsumme 40,00 €",
            "Gewählte Versandart: Paket (Netto):",
            "zzgl. 19% MwSt.:  7,60 €",
            "Gesamtsumme:  47,60 €",
        ]));
        assert_eq!(cents(&values, "gross"), Some(4_760));
        assert_eq!(cents(&values, "vat"), Some(760));
    }

    #[test]
    fn a_weak_gross_label_on_the_line_of_the_tax_is_the_tax() {
        let values = InvoiceCode.read(&input(&[
            "Beispiel Verein e.V.",
            "Zwischensumme (Netto)  20,00 €",
            "Umsatzsteuer (Gesamt)  3,80 €",
            "Umsatzsteuer  zzgl. 3,80 € von 20,00 € (19%)",
            "Summe  23,80 €",
        ]));
        assert_eq!(cents(&values, "gross"), Some(2_380));
        assert_eq!(cents(&values, "vat"), Some(380));
    }

    #[test]
    fn the_tax_is_the_amount_after_its_label_never_its_base_or_the_net_beside_it() {
        let values = InvoiceCode.read(&input(&[
            "Beispiel Versand GmbH",
            "Rechnungsbetrag €  50,10",
            "Im Gesamtbetrag enthaltene MwSt. 8,00 € (19%), Nettobetrag 42,10 €",
        ]));
        assert_eq!(cents(&values, "vat"), Some(800));
        assert_eq!(cents(&values, "net"), Some(4_210));
        assert_eq!(value(&values, "vat_rate"), Some(&Normalized::Percent(19)));
        let base = InvoiceCode.read(&input(&["Umsatzsteuer zzgl. 3,80 € von 20,00 € (19%)"]));
        assert_eq!(cents(&base, "vat"), Some(380));
        let old = InvoiceCode.read(&input(&["Umsatzsteuer 19 % von 1.234,56 = 234,57 EUR"]));
        assert_eq!(cents(&old, "vat"), Some(23_457));
    }

    #[test]
    fn the_total_row_of_a_tills_tax_table_gives_net_tax_and_gross() {
        // Invented, in the shape of a supermarket's receipt sent by mail (#152).
        let values = InvoiceCode.read(&input(&[
            "BEISPIEL MARKT",
            "BROT 2,00 B",
            "SAFT 4,00 A",
            "SUMME EUR 40,10",
            "Betrag EUR 40,10",
            "Steuer % Netto Steuer Brutto",
            "A= 19,0% 3,36 0,64 4,00",
            "B= 7,0% 33,64 2,46 36,10",
            "Gesamtbetrag 37,00 3,10 40,10",
        ]));
        assert_eq!(cents(&values, "net"), Some(3_700));
        assert_eq!(cents(&values, "vat"), Some(310));
        assert_eq!(cents(&values, "gross"), Some(4_010));
        assert_eq!(
            value(&values, "vat_rate"),
            None,
            "two rates are no one rate"
        );
        let wrong = InvoiceCode.read(&input(&[
            "Steuer % Netto Steuer Brutto",
            "Gesamtbetrag 37,00 3,10 41,10",
        ]));
        assert_eq!(
            cents(&wrong, "net"),
            None,
            "a total that does not add up is not taken"
        );
    }

    #[test]
    fn a_price_alone_above_the_tax_it_includes_is_the_gross() {
        // Invented, in the shape of a subscription's mail (#152): labels and amounts on lines of their own.
        let values = InvoiceCode.read(&input(&[
            "Beispiel Cloud",
            "Beispiel Abo (Monatlich)",
            "",
            "4,99 €",
            "",
            "Einschließlich Mehrwertsteuer in Höhe von 19 %0,80 €",
            "Zwischensumme",
            "4,19 €",
        ]));
        assert_eq!(cents(&values, "gross"), Some(499));
        assert_eq!(cents(&values, "vat"), Some(80));
        let labelled = InvoiceCode.read(&input(&[
            "Rechnungsbetrag 12,00 €",
            "7,50 €",
            "inkl. MwSt. 1,20 €",
        ]));
        assert_eq!(
            cents(&labelled, "gross"),
            Some(1_200),
            "a label of the gross comes first"
        );
    }

    #[test]
    fn an_english_receipt_is_read_with_the_euro_beside_its_amount() {
        let values = InvoiceCode.read(&input(&[
            "Beispiel Schließfach GmbH",
            "Amount paid",
            "€2.75",
            "- Amount paid : €2.75",
        ]));
        assert_eq!(cents(&values, "gross"), Some(275));
    }

    #[test]
    fn a_tax_word_after_inkl_or_exkl_names_the_gross_or_the_net() {
        // Invented, in the shapes of #153.
        let store = InvoiceCode.read(&input(&[
            "Beispiel Store GmbH",
            "Netto  MwSt.  MwSt.-Satz",
            "Beispiel Laden 840,00  60,00  1",
            "Gesamtpreis (inkl. MwSt.) EUR  900,00",
        ]));
        assert_eq!(cents(&store, "gross"), Some(90_000));
        assert_eq!(cents(&store, "vat"), None, "the gross is no tax");
        let shop = InvoiceCode.read(&input(&[
            "Beispiel Versand",
            "Summe inkl. USt. € 60.00 12345 Musterstadt",
            "Summe Netto € 50.42",
            "Enthaltene USt. 19% € 9.58",
        ]));
        assert_eq!(cents(&shop, "gross"), Some(6_000));
        assert_eq!(cents(&shop, "net"), Some(5_042));
        assert_eq!(cents(&shop, "vat"), Some(958));
        let paid = InvoiceCode.read(&input(&[
            "Beispiel Technik Ltd",
            "ZWISCHENSUMME:  238,00 €",
            "GESAMT EXKL. STEUER:  200,00 €",
            "GESAMT INKL. STEUER:  238,00 €",
            "AUSSTELLUNGSDATUM:  17.06.2026  OFFENER BETRAG:  0,00 €",
        ]));
        assert_eq!(cents(&paid, "gross"), Some(23_800), "no gross of zero");
        assert_eq!(cents(&paid, "net"), Some(20_000));
    }

    #[test]
    fn the_tax_is_taken_from_the_line_that_prints_it_after_its_label() {
        let values = InvoiceCode.read(&input(&[
            "Beispiel Alquiler S.L.",
            "% IVA Base imponible / Netto (EUR) IVA (EUR) Base imponible / Summe exkl. Ust: 300,00 EUR",
            "21,00 300,00 63,00 IVA : 63,00 EUR",
            "Total factura / Summe inkl. Stu:  363,00 EUR",
        ]));
        assert_eq!(cents(&values, "vat"), Some(6_300));
        assert_eq!(cents(&values, "net"), Some(30_000));
        assert_eq!(cents(&values, "gross"), Some(36_300));
    }

    #[test]
    fn a_label_on_its_own_line_takes_the_amount_below_it() {
        let values = InvoiceCode.read(&input(&[
            "Beispiel Licht GmbH",
            "Netto Summe (ohne MwSt.)",
            "",
            "€ 226.00",
            "Steuern (19%)",
            "",
            "€ 42.94",
            "Gesamtbetrag",
            "",
            "€ 268.94",
        ]));
        assert_eq!(cents(&values, "gross"), Some(26_894));
        assert_eq!(cents(&values, "net"), Some(22_600));
        let glued = InvoiceCode.read(&input(&[
            "Beispiel Markt",
            "Gesamtsumme (inkl. MwSt.) 79,00EUR",
        ]));
        assert_eq!(cents(&glued, "gross"), Some(7_900));
    }

    #[test]
    fn a_tax_table_goes_on_onto_the_next_page() {
        let mut lines = input(&[
            "BEISPIEL MARKT",
            "SUMME EUR 40,10",
            "Steuer % Netto Steuer Brutto",
            "A= 19,0% 3,36 0,64 4,00",
            "B= 7,0% 33,64 2,46 36,10",
            "Gesamtbetrag 37,00 3,10 40,10",
        ])
        .lines;
        for line in &mut lines[3..] {
            line.page = 2;
        }
        let values = InvoiceCode.read(&Input {
            lines,
            ..input(&[])
        });
        assert_eq!(cents(&values, "net"), Some(3_700));
        assert_eq!(cents(&values, "vat"), Some(310));
    }

    #[test]
    fn a_mail_text_is_sent_by_the_name_its_von_line_shows() {
        // Invented, in the shape of #154: the head of a mail is no head of a letter.
        let mail = |from: &str| {
            InvoiceCode.read(&input(&[
                from,
                "An: test@example.com",
                "Datum: 07.01.2026 06:12",
                "Betreff: Deine Rechnung",
                "",
                "Rechnung",
                "Rechnungsnummer R-1",
                "Gesamtbetrag 4,99 €",
            ]))
        };
        assert_eq!(
            value(&mail("Von: Beispiel Shop <noreply@example.com>"), "sender"),
            Some(&Normalized::Text("Beispiel Shop".into()))
        );
        assert_eq!(
            value(&mail("Von: noreply@example.com"), "sender"),
            None,
            "an address alone names nobody, the head is never the sender"
        );
    }

    #[test]
    fn an_english_invoice_mended_from_its_split_text_is_read() {
        // Invented, in the shape of #155, as `mend` gives its lines.
        let lines: Vec<String> = [
            "I nvoice",
            "I nvoice  n u mber  ABCD12 -0001",
            "Beisp iel PBC Bill  to",
            "Date  of  iss u e  M a rch  9 2027",
            "€13 .09  d ue  Ma rch  9 2027",
            "S u btota l  €1 1 .00",
            "Tota l  excl udi ng  ta x  €1 1 .00",
            "Ta x  (1 9%  o n  €1 1 .00)  €2 .09",
            "Tota l  €13 .09",
            "Amou nt  d ue  €13 .09",
        ]
        .iter()
        .map(|text| crate::readers::mend::mend(text))
        .collect();
        let texts: Vec<&str> = lines.iter().map(String::as_str).collect();
        let values = InvoiceCode.read(&input(&texts));
        assert_eq!(cents(&values, "gross"), Some(1_309));
        assert_eq!(cents(&values, "net"), Some(1_100));
        assert_eq!(cents(&values, "vat"), Some(209), "never the base after on");
        assert_eq!(value(&values, "vat_rate"), Some(&Normalized::Percent(19)));
        assert_eq!(
            value(&values, "sender"),
            Some(&Normalized::Text("Beispiel PBC".into()))
        );
        assert_eq!(
            value(&values, "invoice_date"),
            Some(&Normalized::Date(date(2027, 3, 9)))
        );
        assert_eq!(
            crate::kinds::classify(texts.iter().copied()).kind,
            Kind::Invoice
        );
    }

    #[test]
    fn a_vat_set_twice_over_itself_is_the_tax() {
        // Invented, in the shape of #155: "VAT" with its letters set twice.
        let line =
            crate::readers::mend::mend("VAVAT AT  -  Ge rm a ny  (1 9%  o n  €7 .00)  €1 .33");
        let values = InvoiceCode.read(&input(&[
            "Beispiel PBC",
            "Total excluding tax €7.00",
            &line,
            "Total €8.33",
        ]));
        assert_eq!(cents(&values, "vat"), Some(133));
        assert_eq!(cents(&values, "net"), Some(700));
        assert_eq!(cents(&values, "gross"), Some(833));
    }

    #[test]
    fn a_head_of_columns_gives_each_amount_below_it() {
        // Invented, in the shape of #155: the totals as a row under their heads.
        let values = InvoiceCode.read(&input(&[
            "Beispiel Geräte GmbH",
            "Rechnungs-Nr.:  1234567",
            "Nettowarenwert  Frachtkosten  Ust. Pflichtig  Ust. 19,00 %  Rechnungsbetrag",
            "67,00   0,00   67,00   12,73   79,73",
        ]));
        assert_eq!(cents(&values, "gross"), Some(7_973));
        assert_eq!(cents(&values, "net"), Some(6_700));
        assert_eq!(cents(&values, "vat"), Some(1_273));
        assert_eq!(value(&values, "vat_rate"), Some(&Normalized::Percent(19)));
    }

    #[test]
    fn the_owners_address_in_two_columns_and_a_long_firm_at_the_head() {
        // Invented, in the shape of #157.
        let mut owned = input(&[
            "Beispiel Goldschmiede und Uhren seit 1901 GmbH • Musterstraße 4 • 12345 Musterstadt Rechnung",
            "Max Muster",
            "Liefer-/Rechnungsdatum 11.03.2027",
            "Musterweg 7",
            "Kunden-Nr. 1234567",
            "54321 Beispielstadt Bestell-Nr. 7654321A",
            "Rechnungs-Nr. 123456",
            "Rechnungsbetrag €  30,00",
        ]);
        owned.own = vec!["Max Muster".into()];
        assert_eq!(
            value(&InvoiceCode.read(&owned), "sender"),
            Some(&Normalized::Text(
                "Beispiel Goldschmiede und Uhren seit 1901 GmbH".into()
            ))
        );
        owned.lines.remove(0);
        assert_ne!(
            value(&InvoiceCode.read(&owned), "sender"),
            Some(&Normalized::Text("Musterweg 7".into())),
            "the owner's street is never the sender"
        );
    }

    #[test]
    fn a_firm_named_only_by_its_addresses_is_the_sender() {
        // Invented, in the shape of the invoice of a rented car of #157.
        let spanish = InvoiceCode.read(&input(&[
            "Factura /",
            "Alquiler de vehículos sin conductor",
            "Factura n.º / Rechnungsnummer: 0000001234",
            "Contactos: reservas@example.com / www.ejemplo-coches.es",
            "Total factura / Summe inkl. Stu:  120,00 EUR",
        ]));
        assert_eq!(
            value(&spanish, "sender"),
            Some(&Normalized::Text("Ejemplo Coches".into()))
        );
        let practice = InvoiceCode.read(&input(&[
            "Praxis Beispiel",
            "Rechnung Nr. 2027-0042",
            "praxis@example.com  www.praxis-beispiel.de",
            "Rechnungsbetrag 80,00 €",
        ]));
        assert_eq!(
            value(&practice, "sender"),
            Some(&Normalized::Text("Praxis Beispiel".into())),
            "a name that holds the firm of its addresses stays"
        );
        let firm = InvoiceCode.read(&input(&[
            "Beispiel Mietwagen GmbH",
            "Rechnung Nr. 2027-0042",
            "info@example.com  www.ejemplo-coches.es",
            "Rechnungsbetrag 80,00 €",
        ]));
        assert_eq!(
            value(&firm, "sender"),
            Some(&Normalized::Text("Beispiel Mietwagen GmbH".into())),
            "a firm with its legal form at the top stays"
        );
        let mut owners = input(&[
            "Beispiel Laden",
            "Rechnung Nr. 2027-0042",
            "Ihre Mail: max@example.com, www.muster-familie.de",
            "Rechnungsbetrag 80,00 €",
        ]);
        owners.own = vec!["Max Muster".into()];
        assert_eq!(
            value(&InvoiceCode.read(&owners), "sender"),
            Some(&Normalized::Text("Beispiel Laden".into())),
            "the owner's addresses name no sender"
        );
    }

    #[test]
    fn factura_is_a_title_and_no_sender() {
        let values = InvoiceCode.read(&input(&[
            "Factura /",
            "Rechnung",
            "Factura n.º / Rechnungsnummer: 0000001234",
            "Total factura / Summe inkl. Stu:  120,00 EUR",
        ]));
        assert_ne!(
            value(&values, "sender"),
            Some(&Normalized::Text("Factura".into()))
        );
    }
}

#[cfg(test)]
mod means_tests {
    use super::*;
    use crate::kinds::Kind;
    use crate::readers::means;

    fn read(texts: &[&str]) -> Vec<Value> {
        let lines = texts
            .iter()
            .enumerate()
            .map(|(index, text)| Line {
                page: 1,
                text: (*text).into(),
                left: 60.0,
                bottom: 700.0 - 20.0 * index as f64,
                right: 400.0,
                top: 711.0 - 20.0 * index as f64,
            })
            .collect();
        InvoiceCode.read(&Input {
            kind: Kind::Invoice,
            lines,
            e_invoice: None,
            known: Vec::new(),
            own: Vec::new(),
        })
    }

    fn stored(values: &[Value], field: &str) -> Option<String> {
        values
            .iter()
            .find(|value| value.field == field)
            .map(|value| value.value.stored())
    }

    #[test]
    fn an_invoice_names_how_it_was_paid_and_a_credit_note_its_kind() {
        // #167, invented.
        let invoice = read(&[
            "Muster Technik GmbH",
            "Rechnungsnummer R-2026-0042",
            "Rechnungsbetrag 49,90 €",
            "Zahlungsart: Kreditkarte",
        ]);
        assert_eq!(
            stored(&invoice, means::PAID_WITH).as_deref(),
            Some(means::CREDIT_CARD)
        );
        assert_eq!(stored(&invoice, means::CREDIT_NOTE), None);

        let credit = read(&[
            "Muster Versand GmbH",
            "Gutschrift Nr. G-2026-0007",
            "Gesamtbetrag 25,00 €",
        ]);
        assert_eq!(stored(&credit, means::CREDIT_NOTE).as_deref(), Some("1"));
        assert_eq!(stored(&credit, means::PAID_WITH), None);

        let plain = read(&["Muster Technik GmbH", "Rechnungsbetrag 49,90 €"]);
        assert_eq!(stored(&plain, means::PAID_WITH), None);
        assert_eq!(stored(&plain, means::CREDIT_NOTE), None);
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;

    fn line(text: &str) -> Line {
        Line {
            page: 1,
            text: text.to_owned(),
            left: 0.0,
            bottom: 0.0,
            right: 0.0,
            top: 0.0,
        }
    }

    #[test]
    fn an_invoice_names_its_order() {
        let amazon = [
            line("Rechnung"),
            line("Bestellnummer 302-1234567-7654321"),
            line("Gesamtpreis 23,80 €"),
        ];
        assert_eq!(
            order_number(&amazon)
                .map(|value| value.value.stored())
                .as_deref(),
            Some("302-1234567-7654321")
        );
        let shop = [line("Bestellnr.: B-2026-0815"), line("Summe 12,00 €")];
        assert_eq!(
            order_number(&shop)
                .map(|value| value.value.stored())
                .as_deref(),
            Some("B-2026-0815")
        );
        assert_eq!(order_number(&[line("Rechnung R-1")]), None);
    }

    #[test]
    fn a_head_line_gives_the_order_number_and_the_order_date_under_it() {
        // #168 Required 3 and 6, invented: a table whose labels stand on one line and whose values on the next.
        let table = [
            line("Rechnung R-2026-0042"),
            line("Rechnungsdatum Bestellnummer Bestelldatum Zahlungsmittel"),
            line("12.03.2026 WEB-4711-2233 08.01.2026 Onlinezahlung"),
            line("Gesamtbetrag 59,90 €"),
        ];
        assert_eq!(
            order_number(&table)
                .map(|value| value.value.stored())
                .as_deref(),
            Some("WEB-4711-2233")
        );
        assert_eq!(
            order_date(&table)
                .map(|value| value.value.stored())
                .as_deref(),
            Some("2026-01-08")
        );
        // The label and its value on one line, as before.
        let beside = [line("Bestelldatum: 09.11.2026"), line("Summe 12,00 €")];
        assert_eq!(
            order_date(&beside)
                .map(|value| value.value.stored())
                .as_deref(),
            Some("2026-11-09")
        );
        // A sentence that names the label is no head line, and a line of other length says nothing.
        let sentence = [
            line("Bitte nennen Sie bei Fragen Ihre Bestellnummer"),
            line("Kundendienst werktags von 9 bis 17 Uhr"),
        ];
        assert_eq!(order_number(&sentence), None);
        let uneven = [
            line("Rechnungsdatum Bestellnummer Bestelldatum"),
            line("12.03.2026 WEB-4711-2233"),
        ];
        assert_eq!(order_number(&uneven), None);
        assert_eq!(order_date(&uneven), None);
        assert_eq!(order_date(&[line("Rechnung R-1")]), None);
    }
}
