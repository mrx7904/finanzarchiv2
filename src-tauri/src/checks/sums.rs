//! The sum of an invoice and of a payslip.

use std::collections::BTreeMap;

use rusqlite::Connection;

use super::gross::code_proves_gross;
use super::{AGREE, Judged, Outcome, PRESENT, SOURCE, SUM, Seen, cents, values};
use crate::money::Cents;

/// The German rates of the tax, tried where a document prints none.
const GERMAN_RATES: [u32; 2] = [19, 7];
/// A tax may be this many cents off its rate: each side rounds.
const MAX_CENTS_OFF_THE_RATE: i128 = 1;

impl Judged<'_> {
    pub(super) fn invoice_sum(&mut self) -> rusqlite::Result<()> {
        let Some(gross) = cents(&self.chosen, "gross") else {
            return Ok(());
        };
        let parts = sum_parts(&self.chosen, gross, names_a_tax(self.conn, self.document)?);
        self.outcomes
            .push(invoice_sum(parts.net, parts.vat, gross, parts.rate));
        // A model that read the code's tax as the gross is wrong when the code's own tax with its rate proves its
        // gross, as a payslip's sum proves the code.
        if code_proves_gross(&self.values) {
            self.second(
                &[AGREE],
                &["gross"],
                "Das ist die Steuer, und Steuer und Steuersatz des Codes passen zu seinem Bruttobetrag, das bestätigt den Code.",
            );
        }
        // A gross that is sure is not held for a net or a tax nobody read: the gross is what was paid. A sum that
        // is there and does not add up still holds the document.
        let gross_is_sure = self
            .outcomes
            .iter()
            .filter(|outcome| {
                outcome.field == Some("gross") && matches!(outcome.check, PRESENT | SOURCE | AGREE)
            })
            .all(|outcome| outcome.passed);
        if gross_is_sure && sum_only_misses(parts.net, parts.vat) {
            for outcome in self
                .outcomes
                .iter_mut()
                .filter(|outcome| outcome.check == SUM && !outcome.passed)
            {
                outcome.passed = true;
                outcome.detail =
                    "Netto oder Steuer fehlt, es zählt der sichere Bruttobetrag.".into();
            }
        }
        Ok(())
    }

    /// Brutto less every deduction to the cent, each read from its line by the code, proves the code's Brutto and
    /// Netto. A model that reads them otherwise is wrong, and the slip needs no second reader.
    pub(super) fn payslip_sum(&mut self) {
        let (Some(brutto), Some(netto)) =
            (cents(&self.chosen, "brutto"), cents(&self.chosen, "netto"))
        else {
            return;
        };
        let sum = payslip_sum(brutto, &deductions_of(&self.chosen), netto);
        let both_by_code = ["brutto", "netto"].iter().all(|field| {
            self.chosen
                .get(*field)
                .is_some_and(|seen| seen.on_a_line && matches!(seen.family, "code" | "owner"))
        });
        if sum.passed && both_by_code {
            self.second(
                &[AGREE],
                &["brutto", "netto"],
                "Brutto minus Abzüge ergibt das Netto, das bestätigt den Code.",
            );
        }
        self.outcomes.push(sum);
    }
}

/// Whether the sum of an invoice can fail only because the net or the tax is missing: a net without a tax, or a
/// tax of zero without a net. A tax that is there and does not fit is no such case.
fn sum_only_misses(net: Option<Cents>, vat: Option<Cents>) -> bool {
    match (net, vat) {
        (Some(_), None) => true,
        (None, Some(vat)) => vat == Cents::ZERO,
        _ => false,
    }
}

fn names_a_tax(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let texts = crate::documents::lines_of(conn, document)?;
    Ok(texts.iter().any(|text| {
        let lower = text.to_lowercase();
        lower.contains("steuer")
            || ["mwst", "ust", "vat", "tax"]
                .iter()
                .any(|word| crate::readers::parse::has_label(&lower, word))
    }))
}

/// What the sum of an invoice is reckoned with.
struct SumParts {
    net: Option<Cents>,
    vat: Option<Cents>,
    rate: Option<u32>,
}

/// A net or a tax only the model read, on a document that names no tax, is one it made up: a PayPal mail that paid
/// part from the bank and part from the balance. A net of zero beside a gross is a "Zwischensumme 0,00 €". Beside
/// a net, a rate counts only from the reader of the tax, so the rate of one row of a till's table of rates never
/// judges the tax of the whole.
fn sum_parts(chosen: &BTreeMap<String, Seen>, gross: Cents, names_a_tax: bool) -> SumParts {
    let made_up =
        |field: &str| !names_a_tax && chosen.get(field).is_some_and(|seen| seen.family == "model");
    let vat = cents(chosen, "vat").filter(|_| !made_up("vat"));
    let by_owner = chosen.get("net").is_some_and(|seen| seen.family == "owner");
    let net = cents(chosen, "net")
        .filter(|_| !made_up("net"))
        .filter(|net| *net != Cents::ZERO || gross == Cents::ZERO)
        // A net equal to the gross beside a tax is the gross read as the net, whoever read it.
        .filter(|net| by_owner || *net != gross || vat.is_none_or(|vat| vat == Cents::ZERO))
        // A net equal to the tax is the tax read twice: the model's net, the code's tax.
        .filter(|net| by_owner || vat.is_none_or(|vat| vat != *net));
    let rate = chosen
        .get("vat_rate")
        .filter(|rate| {
            net.is_none()
                || rate.family == "owner"
                || chosen
                    .get("vat")
                    .is_some_and(|vat| vat.family == rate.family)
        })
        .and_then(|seen| seen.value.parse().ok());
    SumParts { net, vat, rate }
}

/// The rate at which a tax is contained in a gross within a cent: the rate printed, else a German rate.
fn included_rate(gross: Cents, vat: Cents, rate: Option<u32>) -> Option<u32> {
    let rates = rate.map_or_else(|| GERMAN_RATES.to_vec(), |rate| vec![rate]);
    rates.into_iter().find(|rate| {
        let expected = (i128::from(gross.value()) * i128::from(*rate) + i128::from(100 + rate) / 2)
            .div_euclid(i128::from(100 + rate));
        vat != Cents::ZERO && (expected - i128::from(vat.value())).abs() <= MAX_CENTS_OFF_THE_RATE
    })
}

/// Net plus tax is the gross to the cent, and the tax fits the rate within a cent. A net equal to the gross
/// without any tax is a document that shows no tax, such as a receipt of a payment, and adds up as well.
pub fn invoice_sum(
    net: Option<Cents>,
    vat: Option<Cents>,
    gross: Cents,
    rate: Option<u32>,
) -> Outcome {
    let outcome = |passed, detail| Outcome::of(SUM, Some("gross"), passed, detail);
    match (net, vat) {
        (None, None) => outcome(
            true,
            "Netto und Steuer sind nicht ausgewiesen, es zählt der Bruttobetrag.".into(),
        ),
        (Some(net), None) if net == gross => outcome(
            true,
            "Keine Steuer ausgewiesen, Netto und Brutto sind gleich.".into(),
        ),
        // A document that shows no tax: a rate of a table of rates beside it is no tax.
        (Some(net), Some(vat)) if vat == Cents::ZERO && net == gross => outcome(
            true,
            "Keine Steuer berechnet, Netto und Brutto sind gleich.".into(),
        ),
        // The tax with its rate makes the gross, the net was not read: "(enthält MwSt. in Höhe von 0,96 €)".
        (None, Some(vat)) if included_rate(gross, vat, rate).is_some() => outcome(
            true,
            match (rate, included_rate(gross, vat, rate)) {
                (None, Some(found)) => {
                    format!("Die Steuer {vat} ist zu {found} % im Bruttobetrag {gross} enthalten.")
                }
                _ => format!("Die Steuer {vat} ist im Bruttobetrag {gross} enthalten."),
            },
        ),
        (Some(net), Some(vat)) => {
            if net.checked_add(vat) != Some(gross) {
                return outcome(
                    false,
                    format!("Netto {net} plus Steuer {vat} ergibt nicht den Bruttobetrag {gross}."),
                );
            }
            if let Some(rate) = rate {
                let expected = (i128::from(net.value()) * i128::from(rate) + 50).div_euclid(100);
                if (expected - i128::from(vat.value())).abs() > MAX_CENTS_OFF_THE_RATE {
                    return outcome(
                        false,
                        format!("Die Steuer {vat} passt nicht zu {rate} % von {net}."),
                    );
                }
            }
            outcome(
                true,
                format!("Netto {net} plus Steuer {vat} ergibt {gross}."),
            )
        }
        _ => outcome(
            false,
            "Netto oder Steuer fehlt, die Summe lässt sich nicht prüfen.".into(),
        ),
    }
}

/// The deductions of a payslip that come off the Brutto. A deduction given back, as a settlement of the year's
/// wage tax, is a negative deduction.
pub const DEDUCTIONS: &[&str] = &[
    "lohnsteuer",
    "lohnsteuer_ausgleich",
    "solidaritaetszuschlag",
    "solidaritaetszuschlag_ausgleich",
    "kirchensteuer",
    "kirchensteuer_ausgleich",
    "krankenversicherung",
    "zusatzbeitrag",
    "rentenversicherung",
    "arbeitslosenversicherung",
    "pflegeversicherung",
];

fn is_by_code(seen: &Seen) -> bool {
    matches!(seen.family, "code" | "owner")
}

/// The deductions a payslip's sum takes: where its Brutto and Netto come from the code, only the deductions the
/// code read too, never one the model guessed beside them. A small model gave the sum of the year's wage tax as a
/// solidarity surcharge the slip does not print.
pub fn deductions_of(chosen: &BTreeMap<String, Seen>) -> Vec<Cents> {
    let by_code = |field: &str| chosen.get(field).is_some_and(is_by_code);
    let code_only = by_code("brutto") && by_code("netto");
    DEDUCTIONS
        .iter()
        .filter(|field| !code_only || by_code(field))
        .filter_map(|field| cents(chosen, field))
        .collect()
}

/// Whether a payslip's values read by code add up: Brutto less the code's deductions is its Netto. Then the model
/// is not asked for it: the sum is the second reader.
pub fn payslip_adds_up_by_code(conn: &Connection, document: i64) -> rusqlite::Result<bool> {
    let read_by_code: BTreeMap<String, Seen> = values(conn, document)?
        .iter()
        .filter_map(|(field, seen)| {
            seen.iter()
                .find(|seen| is_by_code(seen))
                .map(|seen| (field.clone(), seen.clone()))
        })
        .collect();
    Ok(
        match (
            cents(&read_by_code, "brutto"),
            cents(&read_by_code, "netto"),
        ) {
            (Some(brutto), Some(netto)) => {
                payslip_sum(brutto, &deductions_of(&read_by_code), netto).passed
            }
            _ => false,
        },
    )
}

/// The Brutto minus every deduction is the Netto to the cent.
pub fn payslip_sum(brutto: Cents, deductions: &[Cents], netto: Cents) -> Outcome {
    let total = deductions
        .iter()
        .try_fold(Cents::ZERO, |sum, deduction| sum.checked_add(*deduction));
    let rest = total.and_then(|total| brutto.checked_sub(total));
    match (total, rest) {
        (Some(total), Some(rest)) if rest == netto => Outcome::of(
            SUM,
            Some("netto"),
            true,
            format!("Brutto {brutto} minus Abzüge {total} ergibt das Netto {netto}."),
        ),
        (Some(total), Some(rest)) => Outcome::of(
            SUM,
            Some("netto"),
            false,
            format!("Brutto {brutto} minus Abzüge {total} ergibt {rest}, gedruckt ist {netto}."),
        ),
        _ => Outcome::of(
            SUM,
            Some("netto"),
            false,
            "Die Abzüge sind zu groß zum Rechnen.".into(),
        ),
    }
}
