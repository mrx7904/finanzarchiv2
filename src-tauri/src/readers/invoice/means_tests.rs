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
