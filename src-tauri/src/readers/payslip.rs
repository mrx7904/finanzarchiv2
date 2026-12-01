//! The code reader of payslips (FA-18, #13): employer, month, Brutto, each deduction and Netto from
//! their labelled lines. A deduction is the amount deducted, never its rate (lesson of 1.0).

use std::sync::LazyLock;

use regex::Regex;

use super::parse::{amounts, has_label, last_amount, month_of};
use super::{Input, Line, Normalized, Reader, Value};
use crate::money::Cents;

/// Labels of each amount, the stronger first. Lower case, compared at the start of a word. The Netto is
/// the legal Netto; a slip that prints only what is paid out gives that as its Netto too (#85).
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

/// The words of a column of the year beside the month, at the head of a table (#85): the amount of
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

pub struct PayslipCode;

fn amount(
    lines: &[Line],
    field: &'static str,
    labels: &[&str],
    year_column: bool,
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
                let (printed, cents) = if year_column {
                    amounts(&line.text).into_iter().next()?
                } else {
                    last_amount(&line.text)?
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

/// A line of a payslip set by wage types (#85): its label, the six figures of the wage type glued to
/// it or after a space, and the amounts after it ("Lohnsteuer 001060 28,16- 335,87",
/// "Gesamt - Brutto001010 1.482,26 * 9.482,30"). The label starts with a letter and ends before the
/// figures.
static WAGE_TYPE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\p{L}.*?\D)\s?(\d{6})\s+(.+)$")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The month of a payslip set by wage types, as its head prints it: "06.26/1".
static WAGE_MONTH: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b(\d{2})\.(\d{2})/\d+\b").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// The field of a wage type by its label, which the slip may cut after 17 letters.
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

/// Reads a payslip set by wage types, when it is one: at least four lines of wage types with a Netto
/// among them. The amount of the month of a deduction is the first with a minus after it ("28,16-"),
/// one without it is given back ("Jahresausgleich 23,87"); a Brutto, Netto or payout is the amount
/// marked "*". Lines with "davon" are part of the line above.
fn by_wage_types(lines: &[Line]) -> Option<Vec<Value>> {
    let rows: Vec<(&Line, &'static str, String)> = lines
        .iter()
        .filter_map(|line| {
            let found = WAGE_TYPE.captures(line.text.trim())?;
            Some((line, wage_field(&found[1])?, found[3].to_owned()))
        })
        .collect();
    if rows.len() < 4 || !rows.iter().any(|(_, field, _)| *field == "netto") {
        return None;
    }
    let mut values = Vec::new();
    for (line, field, rest) in rows {
        if values.iter().any(|value: &Value| value.field == field) {
            continue;
        }
        let found: Vec<(String, Cents, char)> = AMOUNT_AFTER
            .captures_iter(&rest)
            .filter_map(|found| {
                let printed = found[1].to_owned();
                let mark = found
                    .get(2)
                    .and_then(|mark| mark.as_str().trim().chars().next())
                    .unwrap_or(' ');
                Some((printed.clone(), Cents::parse_de(&printed).ok()?, mark))
            })
            .collect();
        let chosen = if field.ends_with("_ausgleich") {
            // A settlement of the year: the month comes first, with a minus taken, without given back.
            found.first().map(|(printed, cents, mark)| {
                if *mark == '-' {
                    (format!("{printed}-"), *cents)
                } else {
                    (printed.clone(), Cents::new(-cents.value()))
                }
            })
        } else if crate::checks::DEDUCTIONS.contains(&field) {
            found
                .iter()
                .find(|(_, _, mark)| *mark == '-')
                .map(|(printed, cents, _)| (format!("{printed}-"), *cents))
                .or_else(|| {
                    found
                        .first()
                        .map(|(printed, cents, _)| (printed.clone(), Cents::new(-cents.value())))
                })
        } else {
            found
                .iter()
                .find(|(_, _, mark)| *mark == '*')
                .or(found.first())
                .map(|(printed, cents, _)| (printed.clone(), *cents))
        };
        if let Some((printed, cents)) = chosen {
            values.push(Value::on(field, printed, Normalized::Cents(cents), line));
        }
    }
    let head = lines.iter().take_while(|line| {
        WAGE_TYPE
            .captures(line.text.trim())
            .is_none_or(|found| wage_field(&found[1]).is_none())
    });
    if let Some((line, found)) = head
        .filter_map(|line| WAGE_MONTH.captures(&line.text).map(|found| (line, found)))
        .next()
    {
        let month: i8 = found[1].parse().ok()?;
        let year: i16 = 2000 + found[2].parse::<i16>().ok()?;
        if (1..=12).contains(&month) {
            values.push(Value::on(
                "period",
                &found[0][..5],
                Normalized::Text(format!("{year:04}-{month:02}")),
                line,
            ));
        }
    }
    Some(values)
}

/// An amount of a line set by wage types with the mark after it: "-" taken off, "*" a sum.
static AMOUNT_AFTER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{1,3}(?:\.\d{3})+,\d{2}|\d+,\d{2})(-|\s\*)?(?:\s|$)")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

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
/// when only both lines give its legal form (#110).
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
    Some(Value::on(
        "employer",
        name.clone(),
        Normalized::Text(name),
        line,
    ))
}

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
        let year_column = lines.iter().any(|line| {
            let lower = line.text.to_lowercase();
            YEAR_COLUMN.iter().any(|word| lower.contains(word)) && amounts(&line.text).is_empty()
        });
        let mut values: Vec<Value> = [employer(lines), period(lines)]
            .into_iter()
            .flatten()
            .collect();
        values.extend(
            AMOUNTS
                .iter()
                .filter_map(|(field, labels)| amount(lines, field, labels, year_column)),
        );
        // A slip that prints its payout only beside no other Netto gives the payout as both.
        if values
            .iter()
            .filter(|value| value.field == "auszahlung")
            .count()
            == 1
            && values
                .iter()
                .find(|value| value.field == "netto")
                .map(|value| &value.value)
                == values
                    .iter()
                    .find(|value| value.field == "auszahlung")
                    .map(|value| &value.value)
        {
            values.retain(|value| value.field != "auszahlung");
        }
        values
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kinds::Kind;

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
            kind: Kind::Payslip,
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

    fn cents(values: &[Value], field: &str) -> Option<i64> {
        match value(values, field) {
            Some(Normalized::Cents(cents)) => Some(cents.value()),
            _ => None,
        }
    }

    #[test]
    fn reads_a_payslip_from_its_labelled_lines() {
        let values = PayslipCode.read(&input(&[
            "Beispiel Maschinenbau GmbH",
            "Verdienstabrechnung März 2026",
            "Personalnummer 00042, Steuerklasse 1",
            "Gesamtbrutto 4.000,00",
            "Lohnsteuer 520,00",
            "Solidaritätszuschlag 0,00",
            "Kirchensteuer 41,60",
            "Krankenversicherung 7,30 % 348,00",
            "Rentenversicherung 372,00 9,30 %",
            "Arbeitslosenversicherung 52,00",
            "Pflegeversicherung 72,00",
            "Auszahlungsbetrag 2.594,40",
        ]));
        assert_eq!(
            value(&values, "employer"),
            Some(&Normalized::Text("Beispiel Maschinenbau GmbH".into()))
        );
        assert_eq!(
            value(&values, "period"),
            Some(&Normalized::Text("2026-03".into()))
        );
        let found: Vec<(&str, i64)> = [
            "brutto",
            "lohnsteuer",
            "solidaritaetszuschlag",
            "kirchensteuer",
            "krankenversicherung",
            "rentenversicherung",
            "arbeitslosenversicherung",
            "pflegeversicherung",
            "netto",
        ]
        .into_iter()
        .filter_map(|field| cents(&values, field).map(|cents| (field, cents)))
        .collect();
        assert_eq!(
            found,
            [
                ("brutto", 400_000),
                ("lohnsteuer", 52_000),
                ("solidaritaetszuschlag", 0),
                ("kirchensteuer", 4_160),
                ("krankenversicherung", 34_800),
                ("rentenversicherung", 37_200),
                ("arbeitslosenversicherung", 5_200),
                ("pflegeversicherung", 7_200),
                ("netto", 259_440),
            ]
        );
        let period = values.iter().find(|value| value.field == "period").unwrap();
        assert_eq!(period.printed, "März 2026");
    }

    #[test]
    fn the_employers_share_and_the_base_are_no_deduction() {
        let values = PayslipCode.read(&input(&[
            "Muster AG",
            "Entgeltabrechnung 11/2026",
            "KV-Brutto 4.000,00",
            "Krankenversicherung Arbeitgeberanteil 292,00",
            "Krankenversicherung 348,00",
            "Lohnsteuer Jahressumme 6.240,00",
            "Lohnsteuer 520,00",
            "Netto 2.600,00",
        ]));
        assert_eq!(cents(&values, "krankenversicherung"), Some(34_800));
        assert_eq!(cents(&values, "lohnsteuer"), Some(52_000));
        assert_eq!(cents(&values, "netto"), Some(260_000));
        assert_eq!(
            value(&values, "period"),
            Some(&Normalized::Text("2026-11".into()))
        );
        assert_eq!(cents(&values, "kirchensteuer"), None, "not on the slip");
    }

    #[test]
    fn the_title_is_never_the_employer() {
        let values = PayslipCode.read(&input(&[
            "Verdienstabrechnung Mai 2026",
            "Beispiel Pflegedienst e.V.",
        ]));
        assert_eq!(
            value(&values, "employer"),
            Some(&Normalized::Text("Beispiel Pflegedienst e.V.".into()))
        );
    }

    /// Invented heads in the shapes found on the owner's payslips (#110).
    #[test]
    fn an_employer_broken_over_two_lines_or_after_a_number_is_named_whole() {
        let employer = |texts: &[&str]| {
            let mut texts = texts.to_vec();
            texts.extend(["Verdienstabrechnung Mai 2026", "Gesamtbrutto 2.000,00"]);
            value(&PayslipCode.read(&input(&texts)), "employer").map(Normalized::stored)
        };
        assert_eq!(
            employer(&["Beispiel Berufskleidungs", "-Service GmbH 06.26/1 22,0"]).as_deref(),
            Some("Beispiel Berufskleidungs-Service GmbH")
        );
        assert_eq!(
            employer(&["1008508  Beispiel Berufskleidungs-Service GmbH"]).as_deref(),
            Some("Beispiel Berufskleidungs-Service GmbH")
        );
        assert_eq!(
            employer(&["Beispiel Maschinenbau GmbH", "-Abteilung Lohn"]).as_deref(),
            Some("Beispiel Maschinenbau GmbH"),
            "a whole name takes no next line"
        );
        assert_eq!(
            employer(&["Praxis Beispiel", "Musterweg 1"]).as_deref(),
            Some("Praxis Beispiel"),
            "a name without a legal form stays alone"
        );
    }

    #[test]
    fn a_payslip_set_by_wage_types_gives_the_month_and_its_marks() {
        // Invented, in the shape of a slip by wage types (#85): the month in the head, a rate before a
        // deduction, the sum of the year after it, an estimate of the Netto and a refund of the year.
        let values = PayslipCode.read(&input(&[
            "Beispiel Werkstatt",
            "-Service GmbH 03.26/1 21,0",
            "Musterweg 1",
            "12345 Musterstadt 01.04.24 30 1 0,0 rk",
            "1000/10 /0000042 01.01.00 30 1111 101 00000000X000",
            "Erika Musterfrau",
            "ab Mon.01",
            "Tarifentgelt 614001 2.000,00 LL",
            "Netto-Hochr. 791061 31,50 LL",
            "Netto-Hochrechnung 31,50 *",
            "Gesamt - Brutto001010 2.100,00 * 6.300,00",
            "EBV-Brutto 001011 2.200,00 6.600,00",
            "Lohnsteuer 001060 150,00- 450,00",
            "LST -Jahresausgle001065 20,00 20,00-",
            "Kirchensteuer 001070 12,00- 36,00",
            "AN Krankenvers. 001100 8,75 183,75- Arbg. 183,75 551,25",
            "davon AN KV EB 001101 Lfd 183,75- 50,00",
            "davon Zusatzbeit001105 25,20-",
            "AN Pflegeversich.001150 1,80 37,80- Arbg. 37,80 113,40",
            "AN Rentenversich.001170 9,30 195,30- Arbg. 195,30 585,90",
            "AN Arbeitslosenve001220 1,30 27,30- Arbg. 27,30 81,90",
            "Netto 001470 1.513,85 *",
            "EBV-Netto 001471 1.600,00",
            "VWL Abzug/Überwei312461 40,00- 120,00",
            "Erstattung von Fo912011 300,00",
            "Überweisungsbetra001474 1.773,85 *",
            "Jahressumme 6.600,00 6.600,00 6.600,00",
        ]));
        let found: Vec<(&str, i64)> = [
            "brutto",
            "lohnsteuer",
            "lohnsteuer_ausgleich",
            "kirchensteuer",
            "krankenversicherung",
            "pflegeversicherung",
            "rentenversicherung",
            "arbeitslosenversicherung",
            "netto",
            "erstattung",
            "auszahlung",
        ]
        .into_iter()
        .filter_map(|field| cents(&values, field).map(|cents| (field, cents)))
        .collect();
        assert_eq!(
            found,
            [
                ("brutto", 210_000),
                ("lohnsteuer", 15_000),
                ("lohnsteuer_ausgleich", -2_000),
                ("kirchensteuer", 1_200),
                ("krankenversicherung", 18_375),
                ("pflegeversicherung", 3_780),
                ("rentenversicherung", 19_530),
                ("arbeitslosenversicherung", 2_730),
                ("netto", 151_385),
                ("erstattung", 30_000),
                ("auszahlung", 177_385),
            ]
        );
        assert_eq!(
            value(&values, "period"),
            Some(&Normalized::Text("2026-03".into()))
        );
        assert_eq!(
            cents(&values, "zusatzbeitrag"),
            None,
            "a part of the line above"
        );
        let deductions: Vec<Cents> = crate::checks::DEDUCTIONS
            .iter()
            .filter_map(|field| cents(&values, field).map(Cents::new))
            .collect();
        assert!(
            crate::checks::payslip_sum(Cents::new(210_000), &deductions, Cents::new(151_385))
                .passed,
            "Brutto less every deduction and the refund is the Netto"
        );
    }

    #[test]
    fn a_payslip_with_a_column_of_the_year_takes_the_month() {
        // Invented, in the shape of a table with "Jahreswerte" (#85): the amount of the month comes
        // first, the deductions carry their minus, the additional contribution is a deduction of its own.
        let values = PayslipCode.read(&input(&[
            "0000042  Beispiel Werkstatt GmbH",
            "Abrechnungsmonat  Mai 2026",
            "Verdienstabrechnung",
            "LA  Text  Betrag EUR  Jahreswerte",
            "102  Tarifentgelt (JLL)  900,00  4500,00",
            "BRG  Gesamtbrutto  900,00  4500,00",
            "BRK  Krankenversicherungsbrutto  900,00  4500,00",
            "KAN  Krankenversicherung AN  -65,70  -328,50",
            "KZA  Krankenversicherung Zusatzbeitrag AN 1,4500 %  -6,53  -32,65",
            "PAN  Pflegeversicherung AN 1,7000 %  -15,30  -76,50",
            "RAN  Rentenversicherung AN  -83,70  -418,50",
            "AAN  Arbeitslosenversicherung AN  -11,70  -58,50",
            "GSN  Gesetzliches Netto  717,07  3585,35",
            "AZB  Auszahlungsbetrag  717,07  3585,35",
        ]));
        assert_eq!(cents(&values, "brutto"), Some(90_000));
        assert_eq!(cents(&values, "krankenversicherung"), Some(6_570));
        assert_eq!(cents(&values, "zusatzbeitrag"), Some(653));
        assert_eq!(cents(&values, "pflegeversicherung"), Some(1_530));
        assert_eq!(cents(&values, "netto"), Some(71_707));
        assert_eq!(
            cents(&values, "auszahlung"),
            None,
            "the payout is the Netto"
        );
        assert_eq!(
            value(&values, "period"),
            Some(&Normalized::Text("2026-05".into()))
        );
        let deductions: Vec<Cents> = crate::checks::DEDUCTIONS
            .iter()
            .filter_map(|field| cents(&values, field).map(Cents::new))
            .collect();
        assert!(
            crate::checks::payslip_sum(Cents::new(90_000), &deductions, Cents::new(71_707)).passed
        );
    }
}
