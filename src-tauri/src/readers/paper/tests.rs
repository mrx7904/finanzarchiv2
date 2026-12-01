use super::*;
use jiff::civil::date;

fn input(kind: Kind, texts: &[&str], known: &[&str]) -> Input {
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
        kind,
        lines,
        e_invoice: None,
        known: known.iter().map(|name| (*name).to_owned()).collect(),
        own: Vec::new(),
    }
}

fn value(values: &[Value], field: &str) -> Option<Normalized> {
    values
        .iter()
        .find(|value| value.field == field)
        .map(|value| value.value.clone())
}

fn text(value: &str) -> Option<Normalized> {
    Some(Normalized::Text(value.to_owned()))
}

#[test]
fn a_report_to_the_social_insurance_gets_its_date_employer_and_title() {
    // Invented, in the shape of an employer's report: two columns run into one line.
    let values = PaperCode.read(&input(
        Kind::Payroll,
        &[
            "1000000/00000000 12345678A123 00000000 01.01.1990",
            "Erika Muster",
            "Musterbusch 4",
            "12345 Musterstadt 10 10000000000 W",
            "01.01.2024 31.12.2024 00000000 00000000 X",
            "24.01.2025",
            "Beispielkasse Beispielwerk",
            "00000000 -Service GmbH",
        ],
        &["Beispielwerk", "Beispielkasse"],
    ));
    assert_eq!(
        value(&values, "date"),
        Some(Normalized::Date(date(2025, 1, 24)))
    );
    assert_eq!(
        value(&values, "sender"),
        text("Beispielwerk"),
        "the employer first"
    );
    assert_eq!(value(&values, "title"), text("SV-Meldung"));
}

#[test]
fn a_letter_gets_the_date_after_its_town_and_never_the_recipient() {
    let values = PaperCode.read(&input(
        Kind::Contract,
        &[
            "Beispielkasse  Kostenloser Service",
            "Beispielstraße 1",
            "12345 Beispielstadt",
            "Herrn",
            "Erika Muster",
            "Musterbusch 4",
            "12345 Musterstadt",
            "Beispielstadt, 14.03.2025",
            "Kostenerstattung für Ihre Zahnreinigung",
        ],
        &["Erika Muster", "Beispielkasse"],
    ));
    assert_eq!(
        value(&values, "date"),
        Some(Normalized::Date(date(2025, 3, 14)))
    );
    assert_eq!(
        value(&values, "sender"),
        text("Beispielkasse"),
        "the recipient is no sender"
    );
    assert_eq!(value(&values, "title"), text("Kostenerstattung"));
}

#[test]
fn a_tax_certificate_is_dated_by_the_end_of_its_period_never_a_birth() {
    let values = PaperCode.read(&input(
        Kind::Payroll,
        &[
            "Ausdruck der elektronischen Lohnsteuerbescheinigung für 2023",
            "geb. 01.01.1990",
            "1.  Bescheinigungszeitraum  01.10.2023 - 31.12.2023",
            "Beispielwerk GmbH, Beispielstraße 13, 12345 Beispielstadt",
        ],
        &["Beispielwerk GmbH"],
    ));
    assert_eq!(
        value(&values, "date"),
        Some(Normalized::Date(date(2023, 12, 31)))
    );
    assert_eq!(value(&values, "sender"), text("Beispielwerk GmbH"));
    assert_eq!(value(&values, "title"), text("Lohnsteuerbescheinigung"));
}

#[test]
fn an_invoice_skips_the_recipients_block_and_finds_its_date_under_the_head() {
    // Invented, in the shape of a letter whose street no pattern knows and whose date stands two
    // lines under "Datum".
    let mut input = input(
        Kind::Invoice,
        &[
            "Herrn",
            "Erika Muster",
            "Musterbusch 4",
            "12345 Musterstadt",
            "Unser Zeichen  Kontakt",
            "Datum",
            "/abc  Max Beispiel    00000/000 -115",
            "\u{f02e} 02.03.2026",
            "Rechnung  Beispielticket  Sommersemester  2026",
            "Bitte gleichen Sie den Rechnungsbetrag bis zum 12.03.2026 aus",
            "Empfänger:  Beispielhochschule gGmbH",
            "Rechnungsbetrag:  208,80   €",
        ],
        &[],
    );
    input.known.clear();
    let values = crate::readers::invoice::InvoiceCode.read(&input);
    assert_eq!(
        value(&values, "invoice_date"),
        Some(Normalized::Date(date(2026, 3, 2)))
    );
    assert_eq!(value(&values, "sender"), text("Beispielhochschule gGmbH"));
}

#[test]
fn a_form_line_and_a_request_are_no_sender() {
    let lines = input(
        Kind::Invoice,
        &[
            "Ausgabenbeleg",
            "Datum:  15/ Mrz 2026",
            "Mitarbeiter:  Muster, Erika",
            "Belege bitte hier aufkleben",
            "Beispielwerk Niederlassung",
        ],
        &[],
    )
    .lines;
    assert_eq!(
        crate::readers::head_line(&lines, &[], &[]).map(|line| line.text.as_str()),
        Some("Beispielwerk Niederlassung")
    );
}

#[test]
fn the_owners_name_and_address_are_never_the_sender_a_shop_above_them_is() {
    // Invented, in the shape of a ticket invoice: the owner's address with no salutation above it.
    let mut ticket = input(
        Kind::Invoice,
        &[
            "Kontakt",
            "Erika  Muster",
            "Musterbusch 4",
            "12345  Musterstadt",
            "Rechnungsdatum:  29.10.2025",
        ],
        &[],
    );
    ticket.own = vec!["Erika Muster".to_owned()];
    assert_eq!(
        crate::readers::head_line(&ticket.lines, &[], &ticket.own),
        None
    );
    // A shop's own address below its name is no recipient's.
    let shop = input(
        Kind::Receipt,
        &[
            "Beispiel Buchhandlung Musterstadt",
            "Hauptstraße 1",
            "12345 Musterstadt",
            "Quittung",
        ],
        &[],
    );
    assert_eq!(
        value(&crate::readers::invoice::InvoiceCode.read(&shop), "sender"),
        text("Beispiel Buchhandlung Musterstadt")
    );
}
