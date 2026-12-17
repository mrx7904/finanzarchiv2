//! The invoices of the corpus: one in six a scan, the last one a Factur-X. The layout with a text layer and its truth
//! also serve the chat corpus.

use finanzarchiv2_lib::pdf::Pdfium;
use jiff::civil::{Date, date};
use serde_json::{Value, json};

use crate::pdf::{Text, attach_factur_x, bytes, pages_pdf, scanned, text};
use crate::{BANK, Rng, SENDERS, Writer, iban, printed, printed_day};

const INVOICES: u32 = 30;
const PAYMENT_DAYS: i64 = 14;

pub struct Invoice {
    pub sender: &'static str,
    pub number: String,
    pub issued: Date,
    pub due: Date,
    pub account: String,
    pub rate: i64,
    pub net: i64,
    pub vat: i64,
    pub gross: i64,
}

pub fn write_invoices(rng: &mut Rng, pdfium: &Pdfium, writer: &Writer) {
    for number in 1..=INVOICES {
        let invoice = draw_invoice(rng, number);
        let mut doc = pages_pdf(&[invoice_texts(&invoice)]);
        let e_invoice = number == INVOICES && attach_factur_x(&mut doc, &factur_x(&invoice));
        let pdf = bytes(doc);
        let scan = number % 6 == 5;
        let pdf = if scan { scanned(pdfium, &pdf) } else { pdf };
        let mut truth = truth_of(&invoice);
        truth["text_layer"] = json!(!scan);
        truth["e_invoice"] = json!(e_invoice);
        writer.write("rechnungen", &format!("rechnung-{number:02}"), &pdf, truth);
    }
}

/// What an invoice with a text layer and without an e-invoice holds, as printed.
pub fn truth_of(invoice: &Invoice) -> Value {
    json!({
        "kind": "invoice",
        "text_layer": true,
        "e_invoice": false,
        "fields": {
            "sender": invoice.sender, "invoice_number": invoice.number, "invoice_date": printed_day(invoice.issued),
            "net": printed(invoice.net), "vat_rate": invoice.rate.to_string(), "vat": printed(invoice.vat), "gross": printed(invoice.gross),
            "due_date": printed_day(invoice.due), "iban": invoice.account,
        },
        "cents": { "net": invoice.net, "vat": invoice.vat, "gross": invoice.gross },
    })
}

/// The invoice as a PDF with a text layer, in the layout the code reads whole.
pub fn text_pdf(invoice: &Invoice) -> Vec<u8> {
    bytes(pages_pdf(&[invoice_texts(invoice)]))
}

/// The values of one invoice, drawn in the order the seed fixes them.
fn draw_invoice(rng: &mut Rng, number: u32) -> Invoice {
    let sender = SENDERS[usize::try_from(rng.below(10)).unwrap_or(0)];
    let issued = date(
        2026,
        i8::try_from(1 + rng.below(12)).unwrap_or(1),
        i8::try_from(1 + rng.below(28)).unwrap_or(1),
    );
    let due = issued
        .checked_add(jiff::Span::new().days(PAYMENT_DAYS))
        .unwrap_or(issued);
    let rate = if number.is_multiple_of(6) { 7 } else { 19 };
    let net = rng.cents(500, 200_000);
    let vat = (net * rate + 50) / 100;
    Invoice {
        sender,
        issued,
        due,
        rate,
        net,
        vat,
        gross: net + vat,
        number: format!("R-2026-{:04}", rng.below(9_000) + 1_000),
        account: iban(rng),
    }
}

fn invoice_texts(invoice: &Invoice) -> Vec<Text> {
    vec![
        text(60, 780, 16, invoice.sender),
        text(60, 762, 9, "Beispielweg 1, 12345 Musterstadt"),
        text(60, 700, 13, "Rechnung"),
        text(60, 680, 10, format!("Rechnungsnummer {}", invoice.number)),
        text(
            60,
            664,
            10,
            format!("Rechnungsdatum {}", printed_day(invoice.issued)),
        ),
        text(60, 620, 10, "Leistung"),
        text(420, 620, 10, "Betrag EUR"),
        text(60, 600, 10, "Leistungen laut Vertrag"),
        text(420, 600, 10, printed(invoice.net)),
        text(60, 560, 10, "Nettobetrag"),
        text(420, 560, 10, printed(invoice.net)),
        text(60, 544, 10, format!("Umsatzsteuer {} %", invoice.rate)),
        text(420, 544, 10, printed(invoice.vat)),
        text(60, 524, 11, "Rechnungsbetrag"),
        text(420, 524, 11, printed(invoice.gross)),
        text(
            60,
            480,
            10,
            format!("Zahlbar bis {}", printed_day(invoice.due)),
        ),
        text(60, 464, 10, format!("{BANK}, IBAN {}", invoice.account)),
    ]
}

fn factur_x(invoice: &Invoice) -> String {
    let amount = |cents: i64| format!("{}.{:02}", cents / 100, cents % 100);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100" xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100" xmlns:udt="urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100">
  <rsm:ExchangedDocument>
    <ram:ID>{number}</ram:ID>
    <ram:TypeCode>380</ram:TypeCode>
    <ram:IssueDateTime><udt:DateTimeString format="102">{issued}</udt:DateTimeString></ram:IssueDateTime>
  </rsm:ExchangedDocument>
  <rsm:SupplyChainTradeTransaction>
    <ram:ApplicableHeaderTradeAgreement>
      <ram:SellerTradeParty><ram:Name>{sender}</ram:Name></ram:SellerTradeParty>
    </ram:ApplicableHeaderTradeAgreement>
    <ram:ApplicableHeaderTradeSettlement>
      <ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>
      <ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>58</ram:TypeCode><ram:PayeePartyCreditorFinancialAccount><ram:IBANID>{iban}</ram:IBANID></ram:PayeePartyCreditorFinancialAccount></ram:SpecifiedTradeSettlementPaymentMeans>
      <ram:ApplicableTradeTax><ram:CalculatedAmount>{vat}</ram:CalculatedAmount><ram:RateApplicablePercent>{rate}</ram:RateApplicablePercent></ram:ApplicableTradeTax>
      <ram:SpecifiedTradePaymentTerms><ram:DueDateDateTime><udt:DateTimeString format="102">{due}</udt:DateTimeString></ram:DueDateDateTime></ram:SpecifiedTradePaymentTerms>
      <ram:SpecifiedTradeSettlementHeaderMonetarySummation>
        <ram:TaxBasisTotalAmount>{net}</ram:TaxBasisTotalAmount>
        <ram:TaxTotalAmount currencyID="EUR">{vat}</ram:TaxTotalAmount>
        <ram:GrandTotalAmount>{gross}</ram:GrandTotalAmount>
      </ram:SpecifiedTradeSettlementHeaderMonetarySummation>
    </ram:ApplicableHeaderTradeSettlement>
  </rsm:SupplyChainTradeTransaction>
</rsm:CrossIndustryInvoice>
"#,
        number = invoice.number,
        sender = invoice.sender,
        rate = invoice.rate,
        issued = invoice.issued.strftime("%Y%m%d"),
        due = invoice.due.strftime("%Y%m%d"),
        iban = invoice.account.replace(' ', ""),
        net = amount(invoice.net),
        vat = amount(invoice.vat),
        gross = amount(invoice.gross),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn invoices_are_drawn_in_every_month_december_too() {
        let mut rng = Rng(2026);
        let months: BTreeSet<i8> = (1..=240)
            .map(|number| draw_invoice(&mut rng, number).issued.month())
            .collect();
        assert_eq!(months, (1..=12).collect::<BTreeSet<i8>>());
    }
}
