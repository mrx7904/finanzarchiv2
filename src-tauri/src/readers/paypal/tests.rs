use super::*;
use crate::kinds::Kind;

pub fn lines(texts: &[&str]) -> Vec<Line> {
    texts
        .iter()
        .enumerate()
        .map(|(at, text)| Line {
            page: 1,
            text: (*text).to_owned(),
            left: 0.0,
            bottom: -(at as f64) - 1.0,
            right: 0.0,
            top: -(at as f64),
        })
        .collect()
}

fn mail(from: &str) -> Vec<Line> {
    lines(&[
        &format!("Von: PayPal <{from}>"),
        "An: test@example.com",
        "Datum: 26.11.2026 10:15",
        "Betreff: Beleg für Ihre Zahlung an Beispiel Musik AB",
        "",
        "Hallo Max Muster!",
        "Sie haben 9,99 € EUR an Beispiel Musik AB gezahlt",
        "Händler Beispiel Musik AB",
        "Transaktionsdatum 25.11.2026",
        "Bestellnummer B1X2Y3",
        "Zwischensumme 9,99 €",
        "Gesamtbetrag 9,99 € EUR",
        "Transaktionscode: 1AB23456CD7890123",
    ])
}

fn stored(values: &[Value], field: &str) -> Option<String> {
    values
        .iter()
        .find(|value| value.field == field)
        .map(|value| value.value.stored())
}

#[test]
fn a_payment_from_the_balance_alone_is_marked_and_one_from_the_bank_is_not() {
    // The source of the money stands under "Bezahlt mit".
    let read = |source: &str| {
        let mut text = mail("service@paypal.de");
        text.extend(lines(&["Bezahlt mit", source]));
        PayPalCode.read(&Input {
            kind: Kind::Receipt,
            lines: text,
            e_invoice: None,
            known: Vec::new(),
            own: Vec::new(),
        })
    };
    let from_balance = read("PayPal-Guthaben 9,99 € EUR");
    assert_eq!(
        stored(&from_balance, crate::readers::means::PAID_FROM).as_deref(),
        Some(crate::readers::means::BALANCE)
    );
    assert_eq!(stored(&from_balance, VIA).as_deref(), Some("PayPal"));
    let from_bank = read("Bankkonto x-1234 9,99 € EUR");
    assert_eq!(stored(&from_bank, crate::readers::means::PAID_FROM), None);
    let partly = read("PayPal-Guthaben 3,00 € EUR");
    assert_eq!(stored(&partly, crate::readers::means::PAID_FROM), None);
}

#[test]
fn a_mail_that_only_authorises_an_amount_is_marked_and_a_payment_is_not() {
    // PayPal's sentence, its subject and its label of an authorisation each mark it.
    let read = |extra: &[&str]| {
        let mut text = mail("service@paypal.de");
        text.extend(lines(extra));
        PayPalCode.read(&Input {
            kind: Kind::Receipt,
            lines: text,
            e_invoice: None,
            known: Vec::new(),
            own: Vec::new(),
        })
    };
    for line in [
        "Sie haben 10,00 € EUR an Beispiel Tankstelle autorisiert",
        "Betreff: Sie haben eine Zahlung autorisiert",
        "Autorisierter Betrag: €10,00 EUR",
    ] {
        assert_eq!(
            stored(&read(&[line]), AUTHORISED).as_deref(),
            Some("1"),
            "{line}"
        );
    }
    // A payment, the foot of every mail, and a till's slip that is no mail of PayPal.
    assert_eq!(stored(&read(&[]), AUTHORISED), None);
    assert_eq!(
        stored(
            &read(&["Wenn Sie diese Zahlung nicht autorisiert haben, melden Sie sich."]),
            AUTHORISED
        ),
        None
    );
    assert!(
        authorises(&lines(&[
            "Von: Muster Markt <kasse@example.com>",
            "*** Autorisierung erfolgt ***"
        ]))
        .is_none()
    );
}

#[test]
fn a_payment_mail_of_paypal_is_read_by_code() {
    let values = PayPalCode.read(&Input {
        kind: Kind::Receipt,
        lines: mail("service@paypal.de"),
        e_invoice: None,
        known: Vec::new(),
        own: Vec::new(),
    });
    assert_eq!(
        stored(&values, "sender").as_deref(),
        Some("Beispiel Musik AB")
    );
    assert_eq!(stored(&values, "gross").as_deref(), Some("999"));
    assert_eq!(
        stored(&values, "invoice_date").as_deref(),
        Some("2026-11-25")
    );
    assert_eq!(
        stored(&values, "invoice_number").as_deref(),
        Some("1AB23456CD7890123")
    );
    assert_eq!(stored(&values, "order_number").as_deref(), Some("B1X2Y3"));
    assert_eq!(stored(&values, VIA).as_deref(), Some("PayPal"));
}

#[test]
fn a_subject_with_letters_whose_lowercase_is_longer_is_cut_right() {
    // "İ" lowers to two letters, so an index of the lowered text lay one byte off.
    let values = PayPalCode.read(&Input {
        kind: Kind::Receipt,
        lines: lines(&[
            "Von: PayPal <service@paypal.de>",
            "Betreff: İİİ Beleg für Ihre Zahlung an Beispiel Musik AB",
            "Gesamtbetrag 9,99 € EUR",
        ]),
        e_invoice: None,
        known: Vec::new(),
        own: Vec::new(),
    });
    assert_eq!(
        stored(&values, "sender").as_deref(),
        Some("Beispiel Musik AB")
    );
}

#[test]
fn only_paypal_own_domains_count() {
    for own in [
        "service@paypal.de",
        "service@paypal.com",
        "noreply@mail.paypal.de",
        "x@e.paypal.co.uk",
    ] {
        assert!(from_paypal(&mail(own)), "{own}");
    }
    // A display name or a local part that says PayPal is not PayPal.
    assert!(!from_paypal(&mail("paypal@example.com")));
    assert!(read_payment(&mail("paypal@example.com")).is_none());
    for other in [
        "paypal.de.example.com",
        "notpaypal.de",
        "paypal-sicherheit.de",
        "example.com",
    ] {
        assert!(!own_domain(other), "{other}");
    }
}

#[test]
fn the_payee_comes_from_the_sentence_or_the_subject_and_the_code_from_the_next_line() {
    let older = lines(&[
        "Von: PayPal <service@paypal.de>",
        "Datum: 02.03.2026 08:00",
        "Betreff: Beleg für Ihre Zahlung an Beispiel Kino…",
        "",
        "Sie haben 12,50 € EUR an Beispiel Kino… gezahlt",
        "Transaktionscode",
        "9ZY87654XW3210987",
    ]);
    let payment = read_payment(&older).unwrap();
    assert_eq!(payment.payee.unwrap().value.stored(), "Beispiel Kino");
    assert_eq!(payment.amount.unwrap().value.stored(), "1250");
    assert_eq!(
        payment.day.unwrap().value.stored(),
        "2026-03-02",
        "the day of the mail"
    );
    assert_eq!(payment.code.unwrap().value.stored(), "9ZY87654XW3210987");

    let subject_only = lines(&[
        "Von: PayPal <service@paypal.de>",
        "Datum: 02.03.2026 08:00",
        "Betreff: Beleg für Ihre Zahlung an Beispiel Verein",
        "",
        "Sie haben 5,00 € EUR an gezahlt",
        "Händler",
    ]);
    let payment = read_payment(&subject_only).unwrap();
    assert_eq!(payment.payee.unwrap().value.stored(), "Beispiel Verein");
    assert!(payment.code.is_none(), "an older layout prints none");
}

fn read(texts: &[&str]) -> Vec<Value> {
    let mut all = vec![
        "Von: service@paypal.de <service@paypal.de>",
        "An: test@example.com",
        "Datum: 14.04.2026 09:30",
    ];
    all.extend_from_slice(texts);
    PayPalCode.read(&Input {
        kind: Kind::Receipt,
        lines: lines(&all),
        e_invoice: None,
        known: Vec::new(),
        own: Vec::new(),
    })
}

#[test]
fn a_purchase_names_its_payee_below_its_label_and_its_sum_net_and_tax() {
    let bought = read(&[
        "Betreff: Beleg für Ihre PayPal-Zahlung",
        "Zahlung an",
        "",
        "Beispiel Schmuck",
        "Versand und Verpackung 0,00 € EUR",
        "Umsatzsteuer 0,00 € EUR",
        "Summe 45,00 € EUR",
    ]);
    assert_eq!(
        stored(&bought, "sender").as_deref(),
        Some("Beispiel Schmuck")
    );
    assert_eq!(stored(&bought, "gross").as_deref(), Some("4500"));
    assert_eq!(stored(&bought, "net"), None, "no net of zero");
    let taxed = read(&[
        "Sie haben 26,00 € EUR an Beispiel Apotheke autorisiert",
        "Zahlung an",
        "Beispiel Apotheke GmbH",
        "Zwischensumme 21,85 €",
        "Steuer 4,15 €",
        "Gesamtbetrag 26,00 € EUR",
    ]);
    assert_eq!(stored(&taxed, "gross").as_deref(), Some("2600"));
    assert_eq!(stored(&taxed, "net").as_deref(), Some("2185"));
    assert_eq!(stored(&taxed, "vat").as_deref(), Some("415"));
}

#[test]
fn a_refund_is_read_by_what_it_gives_back() {
    let refund = read(&[
        "Betreff: Rückzahlung von Beispiel Spiele",
        "Deine Rückzahlung über 3,50 € EUR von Beispiel Spiele wurde veranlasst",
        "Sie haben ursprünglich am 3. Mai 2026 3,90 € EUR an Beispiel Spiele bezahlt.",
        "Rückzahlung insgesamt 3,50 € EUR",
    ]);
    assert_eq!(stored(&refund, "gross").as_deref(), Some("350"));
}

#[test]
fn a_refund_names_who_gives_back() {
    let refund = read(&[
        "Betreff: Rückzahlung",
        "Deine Rückzahlung über 3,50 € EUR von Beispiel Spiele wurde veranlasst",
        "Rückzahlung insgesamt 3,50 € EUR",
    ]);
    assert_eq!(
        stored(&refund, "sender").as_deref(),
        Some("Beispiel Spiele")
    );
}

#[test]
fn a_label_with_a_hyphen_is_no_line_of_the_seller() {
    let paid = read(&[
        "Betreff: Ihr PayPal-Beleg",
        "Sie haben €18,00 EUR an Beispiel Pizza gezahlt",
        "Ihr Transaktionscode:",
        "1AB23456CD7890123",
        "Händler-Transaktions-ID:",
        "123456",
    ]);
    assert_eq!(stored(&paid, "sender").as_deref(), Some("Beispiel Pizza"));
}
