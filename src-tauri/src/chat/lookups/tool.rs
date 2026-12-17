//! Each lookup as the model is told it: its name, what it answers in one German sentence, and what it takes.

use jiff::civil::Date;

use super::{Step, month_of_a_year};

/// What the largest are ranked of.
pub(in crate::chat) const LARGEST: [&str; 3] = ["buchungen", "parteien", "kategorien"];
/// The reckonings the lookup "rechnen" makes.
pub(in crate::chat) const RECKONINGS: [&str; 4] = ["summe", "differenz", "anteil", "mittelwert"];

/// What a lookup takes besides its name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat) enum Param {
    /// The words it searches by, which some cannot run without.
    Query {
        required: bool,
    },
    Year,
    Month,
    /// The second period of a comparison.
    OtherYear,
    OtherMonth,
    /// One of fixed words, which it cannot run without.
    What(&'static [&'static str]),
    Count,
    /// The amounts a reckoning is given.
    Amounts,
}

const QUERY: Param = Param::Query { required: true };
const MAYBE_QUERY: Param = Param::Query { required: false };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat) enum Tool {
    IncomeAndSpending,
    Category,
    Party,
    Bookings,
    Comparison,
    Course,
    Largest,
    Reckoning,
    Documents,
    Salary,
    Recurring,
    Taxes,
    Balances,
    OpenInvoices,
    Hints,
    Moves,
}

impl Tool {
    /// In the order the model is told them.
    pub(in crate::chat) const ALL: [Tool; 16] = [
        Tool::IncomeAndSpending,
        Tool::Category,
        Tool::Party,
        Tool::Bookings,
        Tool::Comparison,
        Tool::Course,
        Tool::Largest,
        Tool::Reckoning,
        Tool::Documents,
        Tool::Salary,
        Tool::Recurring,
        Tool::Taxes,
        Tool::Balances,
        Tool::OpenInvoices,
        Tool::Hints,
        Tool::Moves,
    ];

    /// The name the model calls it by, which a kept answer stores.
    pub(in crate::chat) fn code(self) -> &'static str {
        match self {
            Tool::IncomeAndSpending => "einnahmen_ausgaben",
            Tool::Category => "kategorie",
            Tool::Party => "partei",
            Tool::Bookings => "buchungen",
            Tool::Comparison => "vergleich",
            Tool::Course => "verlauf",
            Tool::Largest => "groesste",
            Tool::Reckoning => "rechnen",
            Tool::Documents => "dokumente",
            Tool::Salary => "gehalt",
            Tool::Recurring => "regelmaessig",
            Tool::Taxes => "steuern",
            Tool::Balances => "kontostand",
            Tool::OpenInvoices => "offene_rechnungen",
            Tool::Hints => "sparhinweise",
            Tool::Moves => "umbuchungen",
        }
    }

    pub(in crate::chat) fn of(code: &str) -> Option<Tool> {
        Tool::ALL.into_iter().find(|tool| tool.code() == code)
    }

    /// What the model is told it answers and takes.
    pub(in crate::chat) fn takes(self) -> &'static str {
        match self {
            Tool::IncomeAndSpending => {
                "Einnahmen, Ausgaben und Saldo eines Jahres (year) oder eines Monats (year, month), mit den größten Kategorien"
            }
            Tool::Category => {
                "Ausgaben oder Einnahmen einer Kategorie (query) in einem Jahr (year) oder Monat (month), mit ihrem Anteil an allen Ausgaben"
            }
            Tool::Party => {
                "Was an einen Zahlungspartner ging oder von ihm kam (query), in einem Jahr (year) oder Monat (month)"
            }
            Tool::Bookings => {
                "Einzelne Buchungen mit Wörtern (query) in Partner oder Verwendungszweck, optional year und month"
            }
            Tool::Comparison => {
                "Vergleicht zwei Zeiträume (year und month gegen other_year und other_month) für Einnahmen und Ausgaben, eine Kategorie oder einen Partner (query): beide Beträge, den Unterschied und die Veränderung in Prozent"
            }
            Tool::Course => {
                "Der Verlauf über die Monate eines Jahres (year) für Einnahmen und Ausgaben, eine Kategorie oder einen Partner (query): jeder Monat mit Namen, der höchste, der niedrigste und der Mittelwert je Monat"
            }
            Tool::Largest => {
                "Die größten Ausgaben eines Jahres (year) oder Monats (month): what ist buchungen, parteien oder kategorien, count wie viele"
            }
            Tool::Reckoning => {
                "Rechnet mit Beträgen, die eine Abfrage vorher geliefert hat: what ist summe, differenz, anteil oder mittelwert, amounts sind die Beträge genau wie im Ergebnis"
            }
            Tool::Documents => {
                "Dokumente mit Wörtern (query) im Namen, Absender oder Text, mit ihren Werten, den passenden Zeilen des Texts und wer eine Rechnung bezahlt hat"
            }
            Tool::Salary => {
                "Brutto, Netto, Abzüge und Erstattungen des Arbeitgebers aus den Lohnabrechnungen eines Jahres (year), oder die Gehaltsabrechnung eines Monats (year, month)"
            }
            Tool::Recurring => "Laufende regelmäßige Zahlungen wie Abos, Verträge, Miete",
            Tool::Taxes => "Was für die Steuererklärung eines Jahres (year) gesammelt ist",
            Tool::Balances => {
                "Der letzte bekannte Kontostand jedes Kontos und aller zusammen, bei einem Depot auch sein Wert und was eingezahlt ist"
            }
            Tool::OpenInvoices => {
                "Rechnungen, die noch nicht bezahlt sind, offen oder überfällig, mit Betrag und Fälligkeit"
            }
            Tool::Hints => {
                "Hinweise des Archivs zu laufenden Kosten: gestiegene Abos, doppelte Verträge, Bankgebühren, Kategorien über dem Vorjahr. Keine Steuern"
            }
            Tool::Moves => {
                "Umbuchungen zwischen eigenen Konten in einem Jahr (year) oder Monat (month), etwa aufs Sparkonto oder ins Depot"
            }
        }
    }

    /// The lookup as the line of steps names it.
    pub(in crate::chat) fn word(self) -> &'static str {
        match self {
            Tool::IncomeAndSpending => "Einnahmen und Ausgaben",
            Tool::Category => "Kategorie",
            Tool::Party => "Partner",
            Tool::Bookings => "Buchungen",
            Tool::Comparison => "Vergleich",
            Tool::Course => "Verlauf",
            Tool::Largest => "Größte",
            Tool::Reckoning => "Rechnung",
            Tool::Documents => "Dokumente",
            Tool::Salary => "Gehalt",
            Tool::Recurring => "Wiederkehrend",
            Tool::Taxes => "Steuern",
            Tool::Balances => "Kontostand",
            Tool::OpenInvoices => "Offene Rechnungen",
            Tool::Hints => "Sparhinweise",
            Tool::Moves => "Umbuchungen",
        }
    }

    /// What it takes besides its name, in the order the model is told.
    pub(in crate::chat) fn params(self) -> &'static [Param] {
        use Param::{Amounts, Count, Month, OtherMonth, OtherYear, What, Year};
        match self {
            Tool::IncomeAndSpending | Tool::Salary | Tool::Moves => &[Year, Month],
            Tool::Category | Tool::Party | Tool::Bookings => &[QUERY, Year, Month],
            Tool::Comparison => &[MAYBE_QUERY, Year, Month, OtherYear, OtherMonth],
            Tool::Course => &[MAYBE_QUERY, Year],
            Tool::Largest => &[What(&LARGEST), Year, Month, Count],
            Tool::Reckoning => &[What(&RECKONINGS), Amounts],
            Tool::Documents => &[QUERY],
            Tool::Taxes => &[Year],
            Tool::Recurring | Tool::Balances | Tool::OpenInvoices | Tool::Hints => &[],
        }
    }

    pub(in crate::chat) fn takes_param(self, param: Param) -> bool {
        self.params().contains(&param)
    }

    /// A lookup without a year is never outside the year a chat is held to.
    pub(in crate::chat) fn has_no_year(self) -> bool {
        !self.takes_param(Param::Year)
    }

    /// The year a lookup searches in: none for one without a year and for bookings searched in every year, else
    /// the year the step names or the running one, which a month without a year is of.
    pub(in crate::chat) fn year_searched(self, step: &Step, today: Date) -> Option<i32> {
        let running = i32::from(today.year());
        match self {
            tool if tool.has_no_year() => None,
            Tool::Bookings => step
                .year
                .or_else(|| month_of_a_year(step.month).map(|_| running)),
            _ => Some(step.year.unwrap_or(running)),
        }
    }

    /// Whether an "Aufstellung" of bookings can be made from what it was asked.
    pub(in crate::chat) fn is_over_bookings(self) -> bool {
        matches!(self, Tool::Category | Tool::Party | Tool::Bookings)
    }
}
