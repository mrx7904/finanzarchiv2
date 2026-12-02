//! The kind of a document from the signals printed in its text (FA-14, #10). No model: the
//! kind decides which readers run, so it must be the same every time and say why.

/// The kinds of documents. Stored as their code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    Invoice,
    Payslip,
    Receipt,
    Statement,
    /// Papers of the payroll that are no payslip: the yearly certificate of the wage tax, a notice to
    /// the social insurance (#99).
    Payroll,
    /// A delivery note, a confirmation of an order or of its shipping: nothing to pay (#99).
    Delivery,
    /// A notice of an office, a tax office or a fund (#99).
    Notice,
    /// A contract, a policy or a letter of an insurance or a health fund (#99).
    Contract,
    Other,
    /// No text to read (a scan or an image), or the signals of two kinds are equally strong.
    Unknown,
}

impl Kind {
    /// Every kind, the unknown last.
    pub const ALL: [Self; 10] = [
        Self::Invoice,
        Self::Payslip,
        Self::Receipt,
        Self::Statement,
        Self::Payroll,
        Self::Delivery,
        Self::Notice,
        Self::Contract,
        Self::Other,
        Self::Unknown,
    ];

    pub fn from_code(code: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|kind| kind.code() == code)
            .unwrap_or(Self::Unknown)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Invoice => "invoice",
            Self::Payslip => "payslip",
            Self::Receipt => "receipt",
            Self::Statement => "statement",
            Self::Payroll => "payroll",
            Self::Delivery => "delivery",
            Self::Notice => "notice",
            Self::Contract => "contract",
            Self::Other => "other",
            Self::Unknown => "unknown",
        }
    }

    /// The German name of the kind, as the window and a name give it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Invoice => "Rechnung",
            Self::Receipt => "Zahlungsbeleg",
            Self::Payslip => "Gehaltsabrechnung",
            Self::Statement => "Kontoauszug",
            Self::Payroll => "Lohnunterlage",
            Self::Delivery => "Lieferschein oder Bestellung",
            Self::Notice => "Bescheid",
            Self::Contract => "Vertrag oder Versicherung",
            Self::Other => "Sonstiges",
            Self::Unknown => "Dokument",
        }
    }

    /// A kind of paper the archive keeps without values of money: it is filed by its kind alone (#99).
    pub fn paper(self) -> bool {
        matches!(
            self,
            Self::Payroll | Self::Delivery | Self::Notice | Self::Contract
        )
    }
}

/// What decided the kind: the kind and the signals found, as written in the signal lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classified {
    pub kind: Kind,
    pub signals: Vec<&'static str>,
}

/// A payment that was made. One of these makes a receipt, before any count, because a receipt
/// carries the signals of its invoice too (lesson of 1.0, the Stripe receipts beside invoices).
const RECEIPT: &[&str] = &[
    "zahlungsbestätigung",
    "zahlungsbeleg",
    "quittung",
    "kassenbon",
    "kassenbeleg",
    "date paid",
    "amount paid",
    "payment receipt",
    "auftragsbestätigung überweisung",
    "ausführungsbestätigung",
    "überweisungsinformationen",
];

const INVOICE: &[&str] = &[
    "rechnung nr",
    "rechnungs-nr",
    "rechnungsnummer",
    "rechnungsdatum",
    "rechnungsbetrag",
    "umsatzsteuer",
    "mehrwertsteuer",
    "mwst",
    "ust-idnr",
    "nettobetrag",
    "zahlbar bis",
    "zahlungsziel",
    "invoice",
    "invoice number",
    "amount due",
];

const PAYSLIP: &[&str] = &[
    "verdienstabrechnung",
    "entgeltabrechnung",
    "gehaltsabrechnung",
    "lohnabrechnung",
    "gesamtbrutto",
    "auszahlungsbetrag",
    "überweisungsbetra",
    "gesamt - brutto",
    "entgeltbescheinigung",
    "lohnsteuer",
    "steuerklasse",
    "rentenversicherung",
    "arbeitslosenversicherung",
    "personalnummer",
];

/// A German social insurance number: twelve characters, a letter in the ninth place (#113).
pub(crate) static SOCIAL_NUMBER: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\b\d{8}[a-z]\d{3}\b")
            .unwrap_or_else(|_| unreachable!("a fixed pattern"))
    });
/// The period of a whole year as a certificate of the wage tax prints it: "01.01.-31.12." (#113).
static YEAR_PERIOD: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"\b01\.01\.\s?-\s?31\.12\.")
        .unwrap_or_else(|_| unreachable!("a fixed pattern"))
});
/// A tax id: eleven figures alone (#113).
static TAX_ID: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r"(?m)^\s*\d{11}\s*$").unwrap_or_else(|_| unreachable!("a fixed pattern"))
});

/// Papers of the payroll that are no payslip (#99).
const PAYROLL_PAPERS: &[&str] = &[
    "lohnsteuerbescheinigung",
    "meldebescheinigung zur sozialversicherung",
    "sozialversicherungsnachweis",
    "deüv",
];

/// The title of a delivery note or a confirmation of an order (#99).
const DELIVERY: &[&str] = &[
    "lieferschein",
    "bestellbestätigung",
    "auftragsbestätigung",
    "versandbestätigung",
    "lieferbestätigung",
];

/// A notice of an office (#99).
const NOTICE: &[&str] = &[
    "steuerbescheid",
    "bescheid für",
    "bescheid über",
    "rechtsbehelfsbelehrung",
    "finanzamt",
    "aktenzeichen",
    "festgesetzt",
    "festsetzung",
];

/// A contract, a policy or a letter of an insurance or a health fund (#99).
const CONTRACT: &[&str] = &[
    "versicherungsschein",
    "vertragsnummer",
    "versicherungsnummer",
    "versichertennummer",
    "versicherungsnehmer",
    "vertragsbeginn",
    "vertragslaufzeit",
    "kündigungsfrist",
    "krankenkasse",
    "versicherung",
    "kostenerstattung",
    "satzungsleistung",
    // The papers of a rented car (#153).
    "mietvertrag",
    "zustandsbericht",
];

const STATEMENT: &[&str] = &[
    "kontoauszug",
    "umsatzübersicht",
    "umsatzanzeige",
    "alter kontostand",
    "neuer kontostand",
    "saldo alt",
    "saldo neu",
    "buchungstag",
    "valuta",
];

/// Two signals of one kind are needed, one alone is too easy to meet by chance.
const NEEDED: usize = 2;

/// The signals that stand at the start of a word, so "abrechnung" does not count as "rechnung".
fn found(text: &str, signals: &[&'static str]) -> Vec<&'static str> {
    signals
        .iter()
        .copied()
        .filter(|signal| {
            text.match_indices(signal).any(|(at, _)| {
                text[..at]
                    .chars()
                    .next_back()
                    .is_none_or(|before| !before.is_alphanumeric())
            })
        })
        .collect()
}

/// The titles of terms of business (#152). Their text speaks of "Rechnungsbetrag" and
/// "Umsatzsteuer" and is no invoice; sent beside an invoice they are a paper of the contract.
pub const TERMS: &[&str] = &["allgemeine geschäftsbedingungen", "widerrufsbelehrung"];

/// The kind of a document from the lines of its pages.
pub fn classify<'a>(lines: impl IntoIterator<Item = &'a str>) -> Classified {
    let lines: Vec<String> = lines.into_iter().map(str::to_lowercase).collect();
    let text = lines.join("\n");
    if text.trim().is_empty() {
        return Classified {
            kind: Kind::Unknown,
            signals: Vec::new(),
        };
    }
    // Terms name themselves in their title, the first lines of the first page.
    let title = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .take(3)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    let terms = found(&title, TERMS);
    if !terms.is_empty() {
        return Classified {
            kind: Kind::Contract,
            signals: terms,
        };
    }
    // A certificate of the year or a notice of the social insurance carries the words of a payslip
    // and is none (#85): kept as another document.
    let mut papers = found(&text, PAYROLL_PAPERS);
    // A form of the payroll that prints only its values (#113): a social insurance number with no
    // word of a payslip, or the year's period beside a tax id.
    if papers.is_empty() && found(&text, PAYSLIP).len() < NEEDED {
        if SOCIAL_NUMBER.is_match(&text) {
            papers.push("sozialversicherungsnummer");
        } else if YEAR_PERIOD.is_match(&text) && TAX_ID.is_match(&text) {
            papers.push("zeitraum und steuer-id");
        }
    }
    if !papers.is_empty() {
        return Classified {
            kind: Kind::Payroll,
            signals: papers,
        };
    }
    let receipt = found(&text, RECEIPT);
    if !receipt.is_empty() {
        return Classified {
            kind: Kind::Receipt,
            signals: receipt,
        };
    }
    // A delivery note or a confirmation names itself and carries no invoice (#99).
    let delivery = found(&text, DELIVERY);
    if !delivery.is_empty() && found(&text, INVOICE).len() < NEEDED {
        return Classified {
            kind: Kind::Delivery,
            signals: delivery,
        };
    }
    let mut scored = [
        (Kind::Invoice, found(&text, INVOICE)),
        (Kind::Payslip, found(&text, PAYSLIP)),
        (Kind::Statement, found(&text, STATEMENT)),
        (Kind::Notice, found(&text, NOTICE)),
        (Kind::Contract, found(&text, CONTRACT)),
    ];
    scored.sort_by_key(|(_, signals)| std::cmp::Reverse(signals.len()));
    let [(first, first_signals), (_, second_signals), ..] = scored;
    if first_signals.len() < NEEDED {
        let mut all = first_signals;
        all.extend(second_signals);
        return Classified {
            kind: Kind::Other,
            signals: all,
        };
    }
    if second_signals.len() == first_signals.len() {
        let mut all = first_signals;
        all.extend(second_signals);
        return Classified {
            kind: Kind::Unknown,
            signals: all,
        };
    }
    Classified {
        kind: first,
        signals: first_signals,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(lines: &[&str]) -> Kind {
        classify(lines.iter().copied()).kind
    }

    #[test]
    fn terms_of_business_are_a_paper_of_the_contract_and_no_invoice() {
        // Invented, in the shape of terms sent beside an invoice (#152).
        let terms = classify([
            "Allgemeine Geschäftsbedingungen und Widerrufsbelehrung",
            "1. Diese AGB gelten zwischen dem Beispiel Hof und dem Kunden.",
            "Alle Preise einschließlich der gesetzlichen Umsatzsteuer.",
            "3. Der Rechnungsbetrag wird mit Zugang der Rechnung fällig.",
        ]);
        assert_eq!(terms.kind, Kind::Contract);
        assert_eq!(
            kind(&[
                "Beispiel Hof GmbH",
                "Rechnung",
                "Rechnungsnummer R-1",
                "Umsatzsteuer 19 % 1,90",
                "Es gelten unsere Allgemeinen Geschäftsbedingungen und die Widerrufsbelehrung.",
            ]),
            Kind::Invoice,
            "an invoice that names its terms below stays an invoice"
        );
    }

    #[test]
    fn names_the_kinds_by_their_signals() {
        assert_eq!(
            kind(&["Rechnung", "Rechnungsnummer R-1", "Umsatzsteuer 19 % 1,90"]),
            Kind::Invoice
        );
        assert_eq!(
            kind(&[
                "Verdienstabrechnung März 2026",
                "Gesamtbrutto 3.800,00",
                "Lohnsteuer 512,33"
            ]),
            Kind::Payslip
        );
        assert_eq!(
            kind(&[
                "Kontoauszug Nr. 3",
                "Alter Kontostand 1,00",
                "Neuer Kontostand 2,00"
            ]),
            Kind::Statement
        );
        assert_eq!(
            kind(&["Liebe Kundin, lieber Kunde", "wir ändern unsere AGB"]),
            Kind::Other
        );
    }

    #[test]
    fn a_payment_confirmation_is_a_receipt_even_with_the_signals_of_its_invoice() {
        let found = classify([
            "Receipt from Beispiel GmbH",
            "Invoice number R-7",
            "Amount paid €21,42",
            "Date paid 28.05.2026",
        ]);
        assert_eq!(found.kind, Kind::Receipt);
        assert_eq!(found.signals, ["date paid", "amount paid"]);
    }

    #[test]
    fn one_signal_is_not_enough_and_a_tie_stays_open() {
        assert_eq!(
            kind(&["Ihre Rechnung finden Sie im Kundenportal"]),
            Kind::Other
        );
        assert_eq!(
            kind(&[
                "Rechnungsnummer 1",
                "Umsatzsteuer",
                "Lohnsteuer",
                "Steuerklasse 1"
            ]),
            Kind::Unknown
        );
    }

    #[test]
    fn a_signal_counts_only_at_the_start_of_a_word() {
        assert_eq!(
            found(
                "verdienstabrechnung",
                &["verdienstabrechnung", "abrechnung"]
            ),
            ["verdienstabrechnung"]
        );
        assert!(found("die verdienstabrechnung", &["rechnungsdatum"]).is_empty());
        assert_eq!(
            found("x rechnungsdatum", &["rechnungsdatum"]),
            ["rechnungsdatum"]
        );
    }

    #[test]
    fn no_text_is_unknown() {
        assert_eq!(classify([]).kind, Kind::Unknown);
        assert_eq!(kind(&["   "]), Kind::Unknown);
    }

    #[test]
    fn the_signals_are_lower_case_so_the_text_can_be_lowered_once() {
        for list in [RECEIPT, INVOICE, PAYSLIP, STATEMENT] {
            assert!(
                list.iter().all(|signal| signal.to_lowercase() == *signal),
                "{list:?}"
            );
        }
    }

    #[test]
    fn papers_without_money_have_kinds_of_their_own() {
        // Invented heads of each paper (#99).
        assert_eq!(
            kind(&[
                "Ausdruck der elektronischen Lohnsteuerbescheinigung für 2026",
                "Bruttoarbeitslohn 30000,00",
                "Einbehaltene Lohnsteuer 3000,00"
            ]),
            Kind::Payroll,
            "a certificate carries the words of a payslip and is none"
        );
        assert_eq!(
            kind(&[
                "Meldebescheinigung zur Sozialversicherung §25 DEÜV",
                "Beitragsgruppenschlüssel 1111"
            ]),
            Kind::Payroll
        );
        assert_eq!(
            kind(&[
                "Lieferschein",
                "Beispiel Versand GmbH",
                "Artikel 4711 Menge 1"
            ]),
            Kind::Delivery
        );
        assert_eq!(
            kind(&[
                "Bestellbestätigung",
                "Rechnungsnummer R-1",
                "Umsatzsteuer 19 % 1,90"
            ]),
            Kind::Invoice,
            "an invoice that names its order stays an invoice"
        );
        assert_eq!(
            kind(&[
                "Finanzamt Musterstadt",
                "Bescheid für 2025 über Einkommensteuer",
                "Die Einkommensteuer wird festgesetzt auf 0,00",
                "Rechtsbehelfsbelehrung"
            ]),
            Kind::Notice
        );
        assert_eq!(
            kind(&[
                "Beispiel Krankenkasse",
                "Versichertennummer X000000000",
                "Kostenerstattung für Ihre Versicherung"
            ]),
            Kind::Contract
        );
        assert_eq!(
            kind(&[
                "Auftragsbestätigung",
                "Auftragsart  Überweisung",
                "Überweisungsinformationen",
                "Betrag  10,00 EUR"
            ]),
            Kind::Receipt,
            "a transfer the bank confirms is a payment made"
        );
        for kind in [Kind::Payroll, Kind::Delivery, Kind::Notice, Kind::Contract] {
            assert_eq!(Kind::from_code(kind.code()), kind);
            assert!(kind.paper());
        }
    }

    #[test]
    fn a_form_of_the_payroll_with_values_only_and_a_letter_of_a_health_fund_are_known() {
        // Invented, in the shapes of #113: forms that print their values and no labels.
        assert_eq!(
            kind(&[
                "1000/0000042 12345678A123 0000042 01.01.2000",
                "Erika Musterfrau",
                "01.01.2026 31.12.2026 1234 1234 X"
            ]),
            Kind::Payroll
        );
        assert_eq!(
            kind(&[
                "**2026**",
                "01.01.-31.12.",
                "1000/0000042 15.714 34",
                "Erika Musterfrau",
                "12345678901"
            ]),
            Kind::Payroll
        );
        assert_eq!(
            kind(&[
                "Beispiel Krankenkasse",
                "Kostenerstattung für Ihre professionelle Zahnreinigung",
                "Versichertennummer: X000000000"
            ]),
            Kind::Contract
        );
        assert_eq!(
            kind(&[
                "Verdienstabrechnung März 2026",
                "Gesamtbrutto 3.800,00",
                "Lohnsteuer 512,33",
                "SV-Nummer 12345678A123"
            ]),
            Kind::Payslip,
            "a payslip with its social insurance number stays a payslip"
        );
    }

    #[test]
    fn the_papers_of_a_rented_car_are_papers_of_the_contract() {
        // Invented, in the shape of #153.
        assert_eq!(
            kind(&[
                "Beispiel Autovermietung",
                "ZUSTANDSBERICHT DES FAHRZEUGS",
                "Mietvertrag Kfz-Kennzeichen Marke / Modell"
            ]),
            Kind::Contract
        );
    }
}
