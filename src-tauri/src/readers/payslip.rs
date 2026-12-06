//! The code reader of payslips: employer, month, Brutto, each deduction and Netto from
//! their labelled lines. A deduction is the amount deducted, never its rate.

use std::num::ParseIntError;
use std::sync::LazyLock;

use regex::Regex;

use super::parse::{THIS_CENTURY, amounts, has_label, last_amount, month_of};
use super::{Input, Line, Normalized, Reader, Value};
use crate::money::Cents;

/// Labels of each amount, the stronger first. Lower case, compared at the start of a word. The Netto is
/// the legal Netto; a slip that prints only what is paid out gives that as its Netto too.
const AMOUNTS: &[(&str, &[&str])] = &[
    (
        "brutto",
        &[
            "gesamtbrutto",
            "gesamt-brutto",
            "gesamt brutto",
            "bruttoverdienst",
            "bruttobezüge",
            "bruttolohn",
            "bruttogehalt",
            "summe brutto",
            "brutto",
        ],
    ),
    ("lohnsteuer", &["lohnsteuer"]),
    (
        "solidaritaetszuschlag",
        &["solidaritätszuschlag", "solidaritaetszuschlag", "solz"],
    ),
    ("kirchensteuer", &["kirchensteuer"]),
    (
        "krankenversicherung",
        &["krankenversicherung", "kv-beitrag", "kv beitrag"],
    ),
    ("zusatzbeitrag", &["zusatzbeitrag"]),
    (
        "rentenversicherung",
        &["rentenversicherung", "rv-beitrag", "rv beitrag"],
    ),
    (
        "arbeitslosenversicherung",
        &["arbeitslosenversicherung", "av-beitrag", "av beitrag"],
    ),
    (
        "pflegeversicherung",
        &["pflegeversicherung", "pv-beitrag", "pv beitrag"],
    ),
    (
        "netto",
        &[
            "gesetzliches netto",
            "nettoverdienst",
            "nettobezüge",
            "nettolohn",
            "nettogehalt",
            "netto",
            "auszahlungsbetrag",
            "überweisungsbetrag",
            "auszahlung",
        ],
    ),
    (
        "auszahlung",
        &["auszahlungsbetrag", "überweisungsbetrag", "auszahlung"],
    ),
    ("erstattung", &["erstattung"]),
];

/// Lines of the employer's share, the base of a contribution or a total of the year: their amount is
/// no deduction of this month.
const NOT_THIS_DEDUCTION: &[&str] = &[
    "arbeitgeber",
    "ag-anteil",
    "ag anteil",
    "brutto",
    "jahres",
    "kumuliert",
    "steuerklasse",
];

/// Lines whose amount is no Netto: an estimate of it, or the Netto of another base.
const NOT_THE_NETTO: &[&str] = &["hochr", "ebv-", "steuer"];

/// The words of a column of the year beside the month, at the head of a table: the amount of
/// the month is then the first of a line, not the last.
const YEAR_COLUMN: &[&str] = &["jahreswert", "jahressumme", "kumuliert"];

/// Lines that name the month of the payslip, the stronger first.
const PERIOD: &[&str] = &[
    "verdienstabrechnung",
    "entgeltabrechnung",
    "gehaltsabrechnung",
    "lohnabrechnung",
    "bezügemitteilung",
    "abrechnungsmonat",
    "abrechnungszeitraum",
    "abrechnung",
    "zeitraum",
    "monat",
];

/// The words of the title, never the employer.
const TITLE: &[&str] = &[
    "verdienstabrechnung",
    "entgeltabrechnung",
    "gehaltsabrechnung",
    "lohnabrechnung",
    "bezügemitteilung",
    "abrechnung",
];

/// How many lines of wage types make a payslip one set by wage types.
const WAGE_ROWS_NEEDED: usize = 4;
/// The end of the field of a settlement of the year.
const SETTLEMENT: &str = "_ausgleich";

pub struct PayslipCode;

impl Reader for PayslipCode {
    fn name(&self) -> String {
        format!("code:{}", super::READERS_VERSION)
    }

    fn read(&self, input: &Input) -> Vec<Value> {
        let lines = &input.lines;
        if let Some(mut values) = by_wage_types(lines) {
            values.extend(employer(lines));
            return values;
        }
        let stands = MonthStands::in_table(lines);
        let mut values: Vec<Value> = [employer(lines), period(lines)]
            .into_iter()
            .flatten()
            .collect();
        values.extend(
            AMOUNTS
                .iter()
                .filter_map(|(field, labels)| amount(lines, field, labels, stands)),
        );
        if payout_is_the_netto(&values) {
            values.retain(|value| value.field != "auszahlung");
        }
        values
    }
}

/// A slip that prints its payout only beside no other Netto gives the payout as both.
fn payout_is_the_netto(values: &[Value]) -> bool {
    let of = |field: &'static str| values.iter().filter(move |value| value.field == field);
    of("auszahlung").count() == 1
        && of("netto").next().map(|value| &value.value)
            == of("auszahlung").next().map(|value| &value.value)
}

/// Where the amount of the month stands in a line of a table.
#[derive(Clone, Copy, PartialEq, Eq)]
enum MonthStands {
    Last,
    /// A column of the year stands beside the month.
    First,
}

impl MonthStands {
    fn in_table(lines: &[Line]) -> Self {
        let year_column = lines.iter().any(|line| {
            let lower = line.text.to_lowercase();
            YEAR_COLUMN.iter().any(|word| lower.contains(word)) && amounts(&line.text).is_empty()
        });
        if year_column { Self::First } else { Self::Last }
    }
}

fn amount(
    lines: &[Line],
    field: &'static str,
    labels: &[&str],
    stands: MonthStands,
) -> Option<Value> {
    let is_deduction = crate::checks::DEDUCTIONS.contains(&field);
    labels.iter().find_map(|label| {
        lines
            .iter()
            .filter(|line| {
                let lower = line.text.to_lowercase();
                has_label(&lower, label)
                    && !(is_deduction
                        && NOT_THIS_DEDUCTION.iter().any(|other| lower.contains(other)))
                    && !(field == "krankenversicherung" && lower.contains("zusatzbeitrag"))
                    && !(field == "netto"
                        && NOT_THE_NETTO.iter().any(|other| lower.contains(other)))
            })
            .find_map(|line| {
                let (printed, cents) = match stands {
                    MonthStands::First => amounts(&line.text).into_iter().next()?,
                    MonthStands::Last => last_amount(&line.text)?,
                };
                // A deduction printed with its minus is the amount taken off.
                let cents = if is_deduction {
                    Cents::new(cents.value().abs())
                } else {
                    cents
                };
                Some(Value::on(field, printed, Normalized::Cents(cents), line))
            })
    })
}

/// A line of a payslip set by wage types: its label, the six figures of the wage type glued to
/// it or after a space, and the amounts after it ("Lohnsteuer 001060 28,16- 335,87",
/// "Gesamt - Brutto001010 1.482,26 * 9.482,30"). The label starts with a letter and ends before the
/// figures.
static WAGE_TYPE: LazyLock<Regex> =
    LazyLock::new(|| crate::fixed::pattern(r"^(\p{L}.*?\D)\s?(\d{6})\s+(.+)$"));

/// The month of a payslip set by wage types, as its head prints it: "06.26/1".
static WAGE_MONTH: LazyLock<Regex> =
    LazyLock::new(|| crate::fixed::pattern(r"\b(\d{2})\.(\d{2})/\d+\b"));

/// An amount of a line set by wage types with the mark after it: "-" taken off, "*" a sum.
static AMOUNT_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    crate::fixed::pattern(r"(\d{1,3}(?:\.\d{3})+,\d{2}|\d+,\d{2})(-|\s\*)?(?:\s|$)")
});

/// The field of a wage type by its label, which the slip may cut short.
fn wage_field(label: &str) -> Option<&'static str> {
    let label = label.trim().to_lowercase();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| label.starts_with(prefix));
    let settles = label.contains("jahresausgl");
    Some(match () {
        () if label.starts_with("davon") => return None,
        () if starts(&["gesamt - brutto", "gesamt-brutto", "gesamtbrutto"]) => "brutto",
        () if starts(&["lst", "lohnsteuer"]) && settles => "lohnsteuer_ausgleich",
        () if label == "lohnsteuer" => "lohnsteuer",
        () if starts(&["kst", "kirchensteuer"]) && settles => "kirchensteuer_ausgleich",
        () if label == "kirchensteuer" => "kirchensteuer",
        () if starts(&["soli", "solz"]) && settles => "solidaritaetszuschlag_ausgleich",
        () if starts(&["soli", "solz"]) => "solidaritaetszuschlag",
        () if starts(&["an krankenvers"]) => "krankenversicherung",
        () if starts(&["an pflegeversich"]) => "pflegeversicherung",
        () if starts(&["an rentenversich"]) => "rentenversicherung",
        () if starts(&["an arbeitslosenve"]) => "arbeitslosenversicherung",
        () if label == "netto" => "netto",
        () if starts(&["überweisungsbetra", "auszahlungsbetra"]) => "auszahlung",
        () if starts(&["erstattung"]) => "erstattung",
        () => return None,
    })
}

/// A line of a wage type the reader knows, with what stands after its figures.
struct WageRow<'a> {
    line: &'a Line,
    field: &'static str,
    rest: String,
}

/// The mark after an amount of a line set by wage types.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    TakenOff,
    Sum,
}

struct Marked {
    printed: String,
    cents: Cents,
    mark: Option<Mark>,
}

impl Marked {
    fn all_in(rest: &str) -> Vec<Self> {
        AMOUNT_AFTER
            .captures_iter(rest)
            .filter_map(|found| {
                let printed = found[1].to_owned();
                let mark = found.get(2).and_then(|mark| match mark.as_str().trim() {
                    "-" => Some(Mark::TakenOff),
                    "*" => Some(Mark::Sum),
                    _ => None,
                });
                let cents = Cents::parse_de(&printed).ok()?;
                Some(Self {
                    printed,
                    cents,
                    mark,
                })
            })
            .collect()
    }

    fn as_printed(&self) -> (String, Cents) {
        (self.printed.clone(), self.cents)
    }

    fn taken_off(&self) -> (String, Cents) {
        (format!("{}-", self.printed), self.cents)
    }

    fn given_back(&self) -> (String, Cents) {
        (self.printed.clone(), Cents::new(-self.cents.value()))
    }
}

/// Reads a payslip set by wage types, when it is one: enough lines of wage types with a Netto among
/// them. Lines with "davon" are part of the line above.
fn by_wage_types(lines: &[Line]) -> Option<Vec<Value>> {
    let rows: Vec<WageRow> = lines
        .iter()
        .filter_map(|line| {
            let found = WAGE_TYPE.captures(line.text.trim())?;
            Some(WageRow {
                line,
                field: wage_field(&found[1])?,
                rest: found[3].to_owned(),
            })
        })
        .collect();
    if rows.len() < WAGE_ROWS_NEEDED || !rows.iter().any(|row| row.field == "netto") {
        return None;
    }
    let mut values: Vec<Value> = Vec::new();
    for row in rows {
        if values.iter().any(|value| value.field == row.field) {
            continue;
        }
        if let Some((printed, cents)) = amount_of_the_month(row.field, &Marked::all_in(&row.rest)) {
            values.push(Value::on(
                row.field,
                printed,
                Normalized::Cents(cents),
                row.line,
            ));
        }
    }
    // A month whose figures are no number: nothing of such a page is taken by wage types.
    values.extend(wage_month(lines).ok()?);
    Some(values)
}

/// The amount of the month of a deduction is the first with a minus after it ("28,16-"), one without
/// it is given back ("Jahresausgleich 23,87"). A Brutto, Netto or payout is the amount marked "*".
fn amount_of_the_month(field: &str, found: &[Marked]) -> Option<(String, Cents)> {
    let first = found.first();
    if field.ends_with(SETTLEMENT) {
        // A settlement of the year: the month comes first, with a minus taken, without given back.
        return first.map(|amount| match amount.mark {
            Some(Mark::TakenOff) => amount.taken_off(),
            _ => amount.given_back(),
        });
    }
    if crate::checks::DEDUCTIONS.contains(&field) {
        return found
            .iter()
            .find(|amount| amount.mark == Some(Mark::TakenOff))
            .map(Marked::taken_off)
            .or_else(|| first.map(Marked::given_back));
    }
    found
        .iter()
        .find(|amount| amount.mark == Some(Mark::Sum))
        .or(first)
        .map(Marked::as_printed)
}

/// The month the head of a payslip set by wage types prints, above its first line of a wage type.
/// `Ok(None)` where the head prints none or one that is no month.
fn wage_month(lines: &[Line]) -> Result<Option<Value>, ParseIntError> {
    let Some((line, found)) = lines
        .iter()
        .take_while(|line| {
            WAGE_TYPE
                .captures(line.text.trim())
                .is_none_or(|found| wage_field(&found[1]).is_none())
        })
        .find_map(|line| WAGE_MONTH.captures(&line.text).map(|found| (line, found)))
    else {
        return Ok(None);
    };
    let month: i8 = found[1].parse()?;
    let year: i16 = THIS_CENTURY + found[2].parse::<i16>()?;
    let Some((printed, _)) = found[0].split_once('/') else {
        return Ok(None);
    };
    Ok((1..=12).contains(&month).then(|| {
        Value::on(
            "period",
            printed,
            Normalized::Text(format!("{year:04}-{month:02}")),
            line,
        )
    }))
}

/// The month, stored as `YYYY-MM`, from the first line that names the period and a month.
fn period(lines: &[Line]) -> Option<Value> {
    PERIOD.iter().find_map(|label| {
        lines
            .iter()
            .filter(|line| has_label(&line.text.to_lowercase(), label))
            .find_map(|line| {
                let (printed, year, month) = month_of(&line.text)?;
                Some(Value::on(
                    "period",
                    printed,
                    Normalized::Text(format!("{year:04}-{month:02}")),
                    line,
                ))
            })
    })
}

/// The line of the head that names the employer. A name broken after its first line goes on in the
/// next with "-" or in lower case ("Beispiel Berufskleidungs" and "-Service GmbH") and is joined
/// when only both lines give its legal form.
fn employer(lines: &[Line]) -> Option<Value> {
    let line = super::head_line(lines, TITLE, &[])?;
    let first = line.text.trim();
    let mut name = super::name::clean(first);
    let next = lines
        .iter()
        .position(|other| std::ptr::eq(other, line))
        .and_then(|at| lines.get(at + 1))
        .filter(|next| next.page == line.page)
        .map(|next| next.text.trim_start())
        .filter(|next| next.starts_with(|c: char| c == '-' || c.is_lowercase()));
    if let Some(next) = next
        && !super::name::has_legal_form(&name)
    {
        let joined = super::name::clean(&format!("{first}{next}"));
        if super::name::has_legal_form(&joined) {
            name = joined;
        }
    }
    Some(Value::text_on("employer", name, line))
}

#[cfg(test)]
mod tests;
