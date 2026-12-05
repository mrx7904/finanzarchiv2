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
    // A table whose labels stand on one line and whose values on the next.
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
    // The label and its value on one line.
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
