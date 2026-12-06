use super::*;
use jiff::civil::date;

const XML: &str = crate::testing::E_INVOICE_XML;

fn value<'a>(read: &'a Read, field: &str) -> Option<&'a Value> {
    read.values.iter().find(|value| value.field == field)
}

#[test]
fn every_field_comes_from_its_element() {
    let read = read_xml(XML.as_bytes());
    assert_eq!(read.problem, None);
    let normalized = |field| value(&read, field).map(|value| value.value.clone());
    assert_eq!(
        normalized("invoice_number"),
        Some(Normalized::Text("R-2026-0042".into()))
    );
    assert_eq!(
        normalized("invoice_date"),
        Some(Normalized::Date(date(2026, 11, 20)))
    );
    assert_eq!(
        normalized("due_date"),
        Some(Normalized::Date(date(2026, 12, 4)))
    );
    assert_eq!(
        normalized("sender"),
        Some(Normalized::Text("Beispiel Stadtwerke & Co. GmbH".into())),
        "the seller, not the buyer or a product"
    );
    assert_eq!(
        normalized("net"),
        Some(Normalized::Cents(Cents::new(123_456)))
    );
    assert_eq!(
        normalized("vat"),
        Some(Normalized::Cents(Cents::new(23_457))),
        "the tax in the currency of the invoice"
    );
    assert_eq!(
        normalized("gross"),
        Some(Normalized::Cents(Cents::new(146_913)))
    );
    assert_eq!(normalized("vat_rate"), Some(Normalized::Percent(19)));
    assert_eq!(
        normalized("iban"),
        Some(Normalized::Text("DE89370400440532013000".into()))
    );
    let gross = value(&read, "gross").unwrap();
    assert_eq!(gross.printed, "1469.13");
    assert_eq!(gross.line, None);
    assert_eq!(
        gross.element.as_deref(),
        Some(
            "SupplyChainTradeTransaction/ApplicableHeaderTradeSettlement/SpecifiedTradeSettlementHeaderMonetarySummation/GrandTotalAmount"
        )
    );
}

#[test]
fn a_broken_or_foreign_xml_gives_no_values_and_says_why() {
    let cut = &XML[..XML.len() / 2];
    let broken = read_xml(cut.as_bytes());
    assert!(broken.values.is_empty());
    assert!(
        matches!(
            broken.problem,
            Some(Unreadable::Broken(_)) | Some(Unreadable::NotCii)
        ),
        "{:?}",
        broken.problem
    );
    let mismatched = read_xml(
        XML.replace("</ram:GrandTotalAmount>", "</ram:Gross>")
            .as_bytes(),
    );
    assert!(
        matches!(mismatched.problem, Some(Unreadable::Broken(_))),
        "{:?}",
        mismatched.problem
    );
    assert!(mismatched.values.is_empty());
    let ubl = read_xml(br#"<Invoice xmlns="urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"><ID>1</ID></Invoice>"#);
    assert_eq!(ubl.problem, Some(Unreadable::NotCii));
    let ferd1 = read_xml(
        br#"<rsm:CrossIndustryInvoice xmlns:rsm="urn:ferd:CrossIndustryDocument:invoice:1p0"/>"#,
    );
    assert_eq!(
        ferd1.problem,
        Some(Unreadable::NotCii),
        "ZUGFeRD 1 is not read"
    );
    assert_eq!(
        read_xml(&[0xff, 0xfe, 0x00]).problem,
        Some(Unreadable::NotUtf8)
    );
    assert_eq!(
        read_xml(&vec![b' '; MAX_BYTES + 1]).problem,
        Some(Unreadable::TooLarge)
    );
}

#[test]
fn a_foreign_currency_keeps_the_amounts_out() {
    let read = read_xml(
        XML.replace(
            "<ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>",
            "<ram:InvoiceCurrencyCode>CHF</ram:InvoiceCurrencyCode>",
        )
        .as_bytes(),
    );
    assert_eq!(read.problem, Some(Unreadable::Currency("CHF".into())));
    assert!(value(&read, "gross").is_none());
    assert!(value(&read, "invoice_number").is_some());
}

#[test]
fn several_rates_give_no_rate_and_odd_dates_none() {
    let two = XML.replace(
            "<ram:SpecifiedTradePaymentTerms>",
            "<ram:ApplicableTradeTax><ram:RateApplicablePercent>7</ram:RateApplicablePercent></ram:ApplicableTradeTax><ram:SpecifiedTradePaymentTerms>",
        );
    assert!(value(&read_xml(two.as_bytes()), "vat_rate").is_none());
    assert_eq!(date_102("20261131", Some("102")), None);
    assert_eq!(date_102("202611", Some("610")), None);
    assert_eq!(date_102("20260229", None), None);
    assert_eq!(whole_percent("5.5"), None);
    assert_eq!(whole_percent("7"), Some(7));
}
