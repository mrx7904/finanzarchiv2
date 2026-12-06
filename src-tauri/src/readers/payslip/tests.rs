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
    // A slip by wage types: the month in the head, a rate before a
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
        crate::checks::payslip_sum(Cents::new(210_000), &deductions, Cents::new(151_385)).passed,
        "Brutto less every deduction and the refund is the Netto"
    );
}

#[test]
fn a_payslip_with_a_column_of_the_year_takes_the_month() {
    // A table with "Jahreswerte": the amount of the month comes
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
    assert!(crate::checks::payslip_sum(Cents::new(90_000), &deductions, Cents::new(71_707)).passed);
}
