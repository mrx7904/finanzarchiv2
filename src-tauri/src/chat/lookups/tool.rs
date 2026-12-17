//! Each lookup as the model is told it: its name, what it answers in one German sentence, and what it takes.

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
    When(When),
    /// The second period of a comparison.
    OtherYear,
    OtherMonth,
    OtherQuarter,
    /// One of fixed words, which it cannot run without.
    What(&'static [&'static str]),
    Count,
    /// The amounts a reckoning is given.
    Amounts,
    Narrow(Narrow),
}

/// What names the time of a lookup besides its year and its month.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat) enum When {
    /// A day of a month, 1 to 31.
    Day,
    Quarter,
    /// The first and the last month of a period.
    From,
    To,
    /// Every year of the archive.
    All,
}

/// What narrows a search of bookings besides its words and its period.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::chat) enum Narrow {
    /// Bounds of the amount of a booking.
    MinAmount,
    MaxAmount,
    /// The words of an account.
    Account,
    /// The words of categories, each one named kept.
    Category,
    /// Money in or money out.
    Direction,
}

const QUERY: Param = Param::Query { required: true };
const MAYBE_QUERY: Param = Param::Query { required: false };
const DAY: Param = Param::When(When::Day);
const QUARTER: Param = Param::When(When::Quarter);
const FROM: Param = Param::When(When::From);
const TO: Param = Param::When(When::To);
const ALL: Param = Param::When(When::All);
/// What a lookup over a period takes, `span::periods_of` reckons it.
const SPAN: [Param; 6] = [Param::Year, Param::Month, QUARTER, FROM, TO, ALL];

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
                "Einnahmen, Ausgaben und Saldo eines Zeitraums, mit den größten Kategorien, wenn er länger als ein Monat ist"
            }
            Tool::Category => {
                "Ausgaben oder Einnahmen einer Kategorie (query) in einem Zeitraum, mit ihrem Anteil an allen Ausgaben"
            }
            Tool::Party => {
                "Was an einen Zahlungspartner ging oder von ihm kam (query), in einem Zeitraum"
            }
            Tool::Bookings => {
                "Einzelne Buchungen eines Zeitraums, ohne Zeitraum aller Jahre: mit Wörtern (query) in Partner oder Verwendungszweck oder ohne, nach Betrag, Konto, Kategorie und Richtung. Nennt Anzahl, Summe je Seite, ersten und letzten Tag und die neuesten (count)"
            }
            Tool::Comparison => {
                "Vergleicht zwei Zeiträume für Einnahmen und Ausgaben, eine Kategorie oder einen Partner (query): beide Beträge, den Unterschied und die Veränderung in Prozent. Der zweite ist other_year, other_month oder other_quarter, ohne sie dieselben Monate ein Jahr früher"
            }
            Tool::Course => {
                "Der Verlauf über die Monate eines Zeitraums für Einnahmen und Ausgaben, eine Kategorie oder einen Partner (query): jeder Monat mit Namen, der höchste, der niedrigste und der Mittelwert je Monat"
            }
            Tool::Largest => {
                "Die größten Ausgaben oder Einnahmen (direction) eines Zeitraums: what ist buchungen, parteien oder kategorien, count wie viele"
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
            Tool::Recurring => {
                "Laufende regelmäßige Zahlungen wie Abos, Verträge, Miete, jede als Eingang oder Ausgang, und was die laufenden Ausgaben und Eingänge zusammen im Monat und im Jahr ausmachen"
            }
            Tool::Taxes => "Was für die Steuererklärung eines Jahres (year) gesammelt ist",
            Tool::Balances => {
                "Der Kontostand jedes Kontos und aller zusammen am Ende eines Tages (year, month, day), ohne sie der letzte bekannte. Bei einem Depot auch sein Wert und was eingezahlt ist"
            }
            Tool::OpenInvoices => {
                "Rechnungen, die noch nicht bezahlt sind, offen oder überfällig, mit Betrag und Fälligkeit, ihrer Zahl und ihrer Summe"
            }
            Tool::Hints => {
                "Hinweise des Archivs zu laufenden Kosten: gestiegene Abos, doppelte Verträge, Bankgebühren, Kategorien über dem Vorjahr. Keine Steuern"
            }
            Tool::Moves => {
                "Umbuchungen zwischen eigenen Konten in einem Zeitraum, etwa aufs Sparkonto oder ins Depot"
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
        use Param::{Amounts, Count, Month, OtherMonth, OtherQuarter, OtherYear, What, Year};
        match self {
            Tool::IncomeAndSpending | Tool::Moves => &SPAN,
            Tool::Category | Tool::Party => &[QUERY, Year, Month, QUARTER, FROM, TO, ALL],
            Tool::Bookings => &[
                MAYBE_QUERY,
                Year,
                Month,
                QUARTER,
                FROM,
                TO,
                ALL,
                Param::Narrow(Narrow::MinAmount),
                Param::Narrow(Narrow::MaxAmount),
                Param::Narrow(Narrow::Account),
                Param::Narrow(Narrow::Category),
                Param::Narrow(Narrow::Direction),
                Count,
            ],
            Tool::Comparison => &[
                MAYBE_QUERY,
                Year,
                Month,
                QUARTER,
                FROM,
                TO,
                ALL,
                OtherYear,
                OtherMonth,
                OtherQuarter,
            ],
            Tool::Course => &[MAYBE_QUERY, Year, Month, QUARTER, FROM, TO, ALL],
            Tool::Largest => &[
                What(&LARGEST),
                Year,
                Month,
                QUARTER,
                FROM,
                TO,
                ALL,
                Param::Narrow(Narrow::Direction),
                Count,
            ],
            Tool::Reckoning => &[What(&RECKONINGS), Amounts],
            Tool::Documents => &[QUERY],
            Tool::Salary => &[Year, Month],
            Tool::Taxes => &[Year],
            Tool::Balances => &[Year, Month, DAY],
            Tool::Recurring | Tool::OpenInvoices | Tool::Hints => &[],
        }
    }

    pub(in crate::chat) fn takes_param(self, param: Param) -> bool {
        self.params().contains(&param)
    }

    /// A lookup without a year is never outside the year a chat is held to.
    pub(in crate::chat) fn has_no_period(self) -> bool {
        !self.takes_param(Param::Year)
    }

    /// Whether it reads the months from a first to a last that `span::periods_of` reckons, more than a year or a
    /// month of it.
    pub(in crate::chat) fn takes_period(self) -> bool {
        self.takes_param(FROM)
    }

    /// Whether an "Aufstellung" of bookings can be made from its step alone. A search of bookings keeps its own, with
    /// the accounts and categories it found.
    pub(in crate::chat) fn is_over_bookings(self) -> bool {
        matches!(self, Tool::Category | Tool::Party)
    }
}
