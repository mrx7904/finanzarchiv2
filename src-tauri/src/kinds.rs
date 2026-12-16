//! The kind of a document from the signals printed in its text. No model: the
//! kind decides which readers run, so it must be the same every time and say why.

/// The kinds of documents. Stored as their code, and sent to the window as that code: `serde` writes each case in
/// lower case, which is the code (`the_kind_crosses_the_border_as_the_code_it_is_stored_as`).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize, specta::Type,
)]
#[serde(rename_all = "lowercase", rename = "DocumentKind")]
pub enum Kind {
    Invoice,
    Payslip,
    Receipt,
    Statement,
    /// Papers of the payroll that are no payslip: the yearly certificate of the wage tax, a notice to
    /// the social insurance.
    Payroll,
    /// A delivery note, a confirmation of an order or of its shipping: nothing to pay.
    Delivery,
    /// A notice of an office, a tax office or a fund.
    Notice,
    /// A contract, a policy or a letter of an insurance or a health fund.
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

    /// The word for the kind in a name and in a question to the model.
    pub fn word(self) -> &'static str {
        match self {
            Self::Other => "Dokument",
            other => other.label(),
        }
    }

    /// A kind of paper the archive keeps without values of money: it is filed by its kind alone.
    pub fn is_paper(self) -> bool {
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

impl Classified {
    fn of(kind: Kind, signals: Vec<&'static str>) -> Self {
        Self { kind, signals }
    }
}

/// A payment that was made. One of these makes a receipt, before any count, because a receipt
/// carries the signals of its invoice too.
const RECEIPT_SIGNALS: &[&str] = &[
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

/// "Rechnung" as a title sets it, letter by letter. The word itself is no signal, it stands in reminders and
/// letters too, but nobody spaces it out inside a sentence.
pub const SPACED_INVOICE_TITLE: &str = "r e c h n u n g";

const INVOICE_SIGNALS: &[&str] = &[
    SPACED_INVOICE_TITLE,
    "rechnung nr",
    "rechnungs-nr",
    "rechnungsnummer",
    "rechnungsdatum",
    "rechnungsbetrag",
    "umsatzsteuer",
    "mehrwertsteuer",
    "mwst",
    "ust-idnr",
    "ust-id-nr",
    "nettobetrag",
    "zahlbar bis",
    "zahlungsziel",
    "invoice",
    "invoice number",
    "amount due",
];

const PAYSLIP_SIGNALS: &[&str] = &[
    "verdienstabrechnung",
    "entgeltabrechnung",
    "gehaltsabrechnung",
    "lohnabrechnung",
    "gesamtbrutto",
    "auszahlungsbetrag",
    // Cut short on purpose: a layout sets a number against the word, without its last letter.
    "überweisungsbetra",
    "gesamt - brutto",
    "entgeltbescheinigung",
    "lohnsteuer",
    "steuerklasse",
    "rentenversicherung",
    "arbeitslosenversicherung",
    "personalnummer",
];

/// A German social insurance number: twelve characters, a letter in the ninth place.
pub(crate) static SOCIAL_NUMBER: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| crate::fixed::pattern(r"\b\d{8}[a-z]\d{3}\b"));
/// The period of a whole year as a certificate of the wage tax prints it: "01.01.-31.12.".
static YEAR_PERIOD: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| crate::fixed::pattern(r"\b01\.01\.\s?-\s?31\.12\."));
/// A tax id: eleven figures alone on their line.
static TAX_ID: std::sync::LazyLock<regex::Regex> =
    std::sync::LazyLock::new(|| crate::fixed::pattern(r"(?m)^\s*\d{11}\s*$"));

const PAYROLL_PAPERS: &[&str] = &[
    "lohnsteuerbescheinigung",
    "meldebescheinigung zur sozialversicherung",
    "sozialversicherungsnachweis",
    "deüv",
];

const DELIVERY_SIGNALS: &[&str] = &[
    "lieferschein",
    "bestellbestätigung",
    "auftragsbestätigung",
    "versandbestätigung",
    "lieferbestätigung",
];

const NOTICE_SIGNALS: &[&str] = &[
    "steuerbescheid",
    "bescheid für",
    "bescheid über",
    "rechtsbehelfsbelehrung",
    "finanzamt",
    "aktenzeichen",
    "festgesetzt",
    "festsetzung",
];

const CONTRACT_SIGNALS: &[&str] = &[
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
    "mietvertrag",
    "zustandsbericht",
];

const STATEMENT_SIGNALS: &[&str] = &[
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

/// The titles of terms of business. Their text speaks of "Rechnungsbetrag" and "Umsatzsteuer" and is
/// no invoice. Sent beside an invoice they are a paper of the contract.
pub const TERMS: &[&str] = &["allgemeine geschäftsbedingungen", "widerrufsbelehrung"];

/// Two signals of one kind are needed, one alone is too easy to meet by chance.
const SIGNALS_NEEDED: usize = 2;
/// Terms name themselves in their title, the first lines of the first page that are not empty.
const TITLE_LINES: usize = 3;

pub fn classify<'a>(lines: impl IntoIterator<Item = &'a str>) -> Classified {
    let lines: Vec<String> = lines.into_iter().map(str::to_lowercase).collect();
    let text = lines.join("\n");
    if text.trim().is_empty() {
        return Classified::of(Kind::Unknown, Vec::new());
    }
    terms_by_title(&lines)
        .or_else(|| payroll_paper(&text))
        .or_else(|| receipt(&text))
        .or_else(|| delivery(&text))
        .unwrap_or_else(|| by_most_signals(&text))
}

fn terms_by_title(lines: &[String]) -> Option<Classified> {
    let title = lines
        .iter()
        .filter(|line| !line.trim().is_empty())
        .take(TITLE_LINES)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    let terms = signals_in(&title, TERMS);
    (!terms.is_empty()).then(|| Classified::of(Kind::Contract, terms))
}

/// A certificate of the year or a notice of the social insurance carries the words of a payslip and
/// is none. A form of the payroll may print only its values: a social insurance number with no word
/// of a payslip, or the period of the year beside a tax id.
fn payroll_paper(text: &str) -> Option<Classified> {
    let mut papers = signals_in(text, PAYROLL_PAPERS);
    if papers.is_empty() && signals_in(text, PAYSLIP_SIGNALS).len() < SIGNALS_NEEDED {
        if SOCIAL_NUMBER.is_match(text) {
            papers.push("sozialversicherungsnummer");
        } else if YEAR_PERIOD.is_match(text) && TAX_ID.is_match(text) {
            papers.push("zeitraum und steuer-id");
        }
    }
    (!papers.is_empty()).then(|| Classified::of(Kind::Payroll, papers))
}

fn receipt(text: &str) -> Option<Classified> {
    let receipt = signals_in(text, RECEIPT_SIGNALS);
    (!receipt.is_empty()).then(|| Classified::of(Kind::Receipt, receipt))
}

/// A delivery note or a confirmation names itself and carries no invoice.
fn delivery(text: &str) -> Option<Classified> {
    let delivery = signals_in(text, DELIVERY_SIGNALS);
    let no_invoice = signals_in(text, INVOICE_SIGNALS).len() < SIGNALS_NEEDED;
    (!delivery.is_empty() && no_invoice).then(|| Classified::of(Kind::Delivery, delivery))
}

/// The kind with the most signals. Too few of them are another document, a tie stays open.
fn by_most_signals(text: &str) -> Classified {
    let mut scored = [
        (Kind::Invoice, signals_in(text, INVOICE_SIGNALS)),
        (Kind::Payslip, signals_in(text, PAYSLIP_SIGNALS)),
        (Kind::Statement, signals_in(text, STATEMENT_SIGNALS)),
        (Kind::Notice, signals_in(text, NOTICE_SIGNALS)),
        (Kind::Contract, signals_in(text, CONTRACT_SIGNALS)),
    ];
    scored.sort_by_key(|(_, signals)| std::cmp::Reverse(signals.len()));
    let [(strongest, signals), (_, next_signals), ..] = scored;
    let undecided = if signals.len() < SIGNALS_NEEDED {
        Some(Kind::Other)
    } else if next_signals.len() == signals.len() {
        Some(Kind::Unknown)
    } else {
        None
    };
    match undecided {
        Some(kind) => {
            let mut both = signals;
            both.extend(next_signals);
            Classified::of(kind, both)
        }
        None => Classified::of(strongest, signals),
    }
}

/// The signals that stand at the start of a word, so "abrechnung" does not count as "rechnung".
fn signals_in(text: &str, signals: &[&'static str]) -> Vec<&'static str> {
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

#[cfg(test)]
mod border;

#[cfg(test)]
mod tests {
    use super::*;

    fn kind(lines: &[&str]) -> Kind {
        classify(lines.iter().copied()).kind
    }

    #[test]
    fn terms_of_business_are_a_paper_of_the_contract_and_no_invoice() {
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
    fn a_title_spaced_letter_by_letter_and_a_hyphened_tax_id_are_signals_of_an_invoice() {
        let found = classify([
            "USt-ID-Nr.: 000",
            "R E C H N U N G: 100200 Debitorennummer: 20001",
            "Studiengebühren pro Monat 495,00",
        ]);
        assert_eq!(found.kind, Kind::Invoice);
        assert_eq!(found.signals, [SPACED_INVOICE_TITLE, "ust-id-nr"]);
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
            signals_in(
                "verdienstabrechnung",
                &["verdienstabrechnung", "abrechnung"]
            ),
            ["verdienstabrechnung"]
        );
        assert!(signals_in("die verdienstabrechnung", &["rechnungsdatum"]).is_empty());
        assert_eq!(
            signals_in("x rechnungsdatum", &["rechnungsdatum"]),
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
        for list in [
            RECEIPT_SIGNALS,
            INVOICE_SIGNALS,
            PAYSLIP_SIGNALS,
            STATEMENT_SIGNALS,
        ] {
            assert!(
                list.iter().all(|signal| signal.to_lowercase() == *signal),
                "{list:?}"
            );
        }
    }

    #[test]
    fn papers_without_money_have_kinds_of_their_own() {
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
            assert!(kind.is_paper());
        }
    }

    #[test]
    fn a_form_of_the_payroll_with_values_only_and_a_letter_of_a_health_fund_are_known() {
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
