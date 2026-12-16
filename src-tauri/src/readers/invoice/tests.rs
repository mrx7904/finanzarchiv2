use super::item::shortened;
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

/// An invoice in the layout of a marketplace, sold by `seller`.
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

/// Heads in the shapes invoices have, each with the sender a person would name.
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
        sender(&["M MS  E -Com merce  G mbH  M ed i a -Bei spi el -Str.  1  85046  I ng ol stadt"])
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
        shortened("Beispiel Monitor 27 Zoll mit sehr langem Namen der weitergeht | B0X").as_deref(),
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
    .map(|text| crate::readers::mend::mend_line(text))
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
    let line =
        crate::readers::mend::mend_line("VAVAT AT  -  Ge rm a ny  (1 9%  o n  €7 .00)  €1 .33");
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

#[test]
fn a_letter_with_a_spaced_title_gives_its_number_date_gross_and_the_firm_that_signs() {
    let values = InvoiceCode.read(&input(&[
        "Erika Beispiel",
        "Beispielweg 1",
        "12345 Musterstadt",
        "USt-ID-Nr.: 000",
        "27.10.2026",
        "R E C H N U N G: 100200 Debitorennummer: 20001  Studiengruppe:",
        "AB12C",
        "Vereinbarungsgemäß berechnen wir Ihnen die Studiengebühren für das",
        "Studium an der Beispielhochschule in Musterstadt.",
        "Kontakt bei Rückfragen: buchhaltung@example.com",
        "Abrechnungszeitraum  Einzelpreis  Gesamtpreis",
        "Rechnung für:  Erika Beispiel",
        "Studiengebühren pro Monat  November 2026  495,00  1  MO  495,00",
        "Endbetrag  EUR 495,00",
        "Umsatzsteuerbefreiung gem. §4 Nr. 21 a), bb), UStG",
        "Mit freundlichen Grüßen",
        "Beispielhochschule Musterland gGmbH",
        "i.A.",
    ]));
    let text = |text: &str| Some(Normalized::Text(text.into()));
    assert_eq!(value(&values, "invoice_number").cloned(), text("100200"));
    assert_eq!(
        value(&values, "invoice_date"),
        Some(&Normalized::Date(date(2026, 10, 27)))
    );
    assert_eq!(cents(&values, "gross"), Some(49_500));
    assert_eq!(
        value(&values, "sender").cloned(),
        text("Beispielhochschule Musterland gGmbH")
    );
    assert_eq!(value(&values, "vat"), None, "an exemption is no tax");
}

#[test]
fn a_person_who_signs_is_not_the_sender() {
    let values = InvoiceCode.read(&input(&[
        "Beispiel Werkstatt",
        "Rechnungsnummer R-1",
        "Mit freundlichen Grüßen",
        "Erika Beispiel",
    ]));
    assert_eq!(
        value(&values, "sender"),
        Some(&Normalized::Text("Beispiel Werkstatt".into()))
    );
}

#[test]
fn a_mail_keeps_the_sender_of_its_head_over_the_firm_that_signs() {
    let values = InvoiceCode.read(&input(&[
        "Von: Beispiel Service <service@example.com>",
        "An: erika@example.com",
        "Datum: 15.04.2026 14:10",
        "Betreff: Ihre Rechnung",
        "Mit freundlichen Grüßen",
        "Ihre Muster AG",
    ]));
    assert_eq!(
        value(&values, "sender"),
        Some(&Normalized::Text("Beispiel Service".into()))
    );
}
