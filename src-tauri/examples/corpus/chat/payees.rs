//! Who the household of the chat corpus pays and is paid by, and how often. Every name is invented, none is a sender of
//! the corpus of the readers. The names carry no legal form, since a party is named without one.

/// When a payee is paid.
pub enum Rhythm {
    /// Every month on `day`, `cents`, and `by` more from the month `raised` on.
    Monthly {
        day: i8,
        cents: i64,
        raised: Option<(Month, i64)>,
    },
    /// Once a year in `month` on `day`.
    Yearly { month: i8, day: i8, cents: i64 },
    /// Between `times.0` and `times.1` times a month, each between `cents.0` and `cents.1`, none in `except`.
    Drawn {
        times: (u64, u64),
        cents: (i64, i64),
        except: &'static [Month],
    },
}

/// A month of a year, 1 for January.
pub type Month = (i16, i8);
/// A day as year, month and day of the month.
pub type Day = (i16, i8, i8);

pub struct Payee {
    pub name: &'static str,
    /// One of the categories the app seeds.
    pub category: &'static str,
    pub kind: &'static str,
    pub rhythm: Rhythm,
}

pub const RENT: &str = "Wohnbau Lindenhof";
pub const TELECOM: &str = "Funkhaus Telekom";
pub const INSURANCE: &str = "Nordlicht Versicherung";
pub const SWEEP: &str = "Kaminkehrer Ostviertel";
pub const CLOTHES: &str = "Modehaus Kranich";
pub const CAFE: &str = "Café Morgenrot";
/// The month without a booking of the café, which has bookings in every other month.
pub const CAFE_CLOSED: Month = (2024, 5);
/// The month a refund of the clothes is larger than what was spent on them.
pub const REFUND_MONTH: Month = (2024, 3);

/// The payees of the money out of the Girokonto that come back by a rhythm.
pub const PAYEES: &[Payee] = &[
    Payee {
        name: RENT,
        category: "Miete und Wohnen",
        kind: "Dauerauftragsbelast",
        rhythm: Rhythm::Monthly {
            day: 1,
            cents: 84_500,
            raised: None,
        },
    },
    Payee {
        name: "Nordlicht Energie",
        category: "Strom und Heizung",
        kind: "Basislastschrift",
        rhythm: Rhythm::Monthly {
            day: 5,
            cents: 9_600,
            raised: None,
        },
    },
    Payee {
        name: TELECOM,
        category: "Internet und Telefon",
        kind: "Basislastschrift",
        rhythm: Rhythm::Monthly {
            day: 20,
            cents: 3_995,
            raised: None,
        },
    },
    Payee {
        name: "Streamwelt Medien",
        category: "Abos und Medien",
        kind: "Basislastschrift",
        rhythm: Rhythm::Monthly {
            day: 15,
            cents: 1_299,
            raised: Some(((2024, 9), 200)),
        },
    },
    Payee {
        name: "Sonnenhof Kita",
        category: "Kinder",
        kind: "Basislastschrift",
        rhythm: Rhythm::Monthly {
            day: 2,
            cents: 18_000,
            raised: None,
        },
    },
    Payee {
        name: "Fitnesspark Ahornweg",
        category: "Freizeit und Hobby",
        kind: "Basislastschrift",
        rhythm: Rhythm::Monthly {
            day: 3,
            cents: 2_990,
            raised: None,
        },
    },
    Payee {
        name: INSURANCE,
        category: "Versicherungen",
        kind: "Basislastschrift",
        rhythm: Rhythm::Yearly {
            month: 1,
            day: 10,
            cents: 41_280,
        },
    },
    Payee {
        name: SWEEP,
        category: "Miete und Wohnen",
        kind: "Überweisungsauftrag",
        rhythm: Rhythm::Yearly {
            month: 9,
            day: 12,
            cents: 8_644,
        },
    },
    Payee {
        name: "Kolbe Frischmarkt",
        category: "Lebensmittel",
        kind: "Kartenzahlung girocard",
        rhythm: Rhythm::Drawn {
            times: (2, 5),
            cents: (1_250, 9_500),
            except: &[],
        },
    },
    Payee {
        name: CAFE,
        category: "Restaurant und Café",
        kind: "Kartenzahlung girocard",
        rhythm: Rhythm::Drawn {
            times: (1, 3),
            cents: (600, 4_800),
            except: &[CAFE_CLOSED],
        },
    },
    Payee {
        name: "Sonnenhof Apotheke",
        category: "Gesundheit und Apotheke",
        kind: "Kartenzahlung girocard",
        rhythm: Rhythm::Drawn {
            times: (0, 2),
            cents: (500, 6_000),
            except: &[],
        },
    },
    Payee {
        name: "Tankstelle Wegwarte",
        category: "Auto und Tanken",
        kind: "Kartenzahlung girocard",
        rhythm: Rhythm::Drawn {
            times: (1, 3),
            cents: (4_000, 8_500),
            except: &[],
        },
    },
    Payee {
        name: CLOTHES,
        category: "Kleidung",
        kind: "Kartenzahlung girocard",
        rhythm: Rhythm::Drawn {
            times: (0, 1),
            cents: (2_000, 12_000),
            except: &[(2024, 2), REFUND_MONTH],
        },
    },
    Payee {
        name: "Drogerie Federleicht",
        category: "Drogerie und Haushalt",
        kind: "Kartenzahlung girocard",
        rhythm: Rhythm::Drawn {
            times: (1, 2),
            cents: (800, 4_500),
            except: &[],
        },
    },
];

/// The employer, who transfers the Netto of each payslip.
pub const EMPLOYER: &str = "Beispiel Arbeitgeber";
pub const SALARY_DAY: i8 = 28;
/// The bank of both accounts, which pays the interest of the Tagesgeld.
pub const BANK: &str = "Musterbank";

/// A payment once, with the invoice it pays where there is one: who, the day of the payment, the cents, and the days
/// of the invoice and of its due date, `None` for a payment without an invoice.
pub struct Once {
    pub name: &'static str,
    pub category: &'static str,
    pub paid: Option<Day>,
    pub cents: i64,
    pub invoiced: Option<(Day, Day)>,
}

/// Payments once, and the invoices that are not paid by the last statement: two open on the day of the corpus, one
/// overdue.
pub const ONCE: &[Once] = &[
    Once {
        name: "Werkstatt Ahornweg",
        category: "Auto und Tanken",
        paid: Some((2023, 10, 16)),
        cents: 128_450,
        invoiced: Some(((2023, 10, 9), (2023, 10, 23))),
    },
    Once {
        name: "Werkstatt Ahornweg",
        category: "Auto und Tanken",
        paid: Some((2024, 9, 18)),
        cents: 18_900,
        invoiced: Some(((2024, 9, 10), (2024, 9, 24))),
    },
    Once {
        name: "Reisebüro Wolkenweit",
        category: "Reisen und Urlaub",
        paid: Some((2024, 6, 3)),
        cents: 198_016,
        invoiced: Some(((2024, 5, 27), (2024, 6, 10))),
    },
    Once {
        name: "Elektro Blitzlicht",
        category: "Einkäufe und Elektronik",
        paid: Some((2024, 11, 25)),
        cents: 64_900,
        invoiced: Some(((2024, 11, 22), (2024, 12, 6))),
    },
    Once {
        name: PAINTER,
        category: "Miete und Wohnen",
        paid: Some((2024, 4, 22)),
        cents: 115_000,
        invoiced: Some(((2024, 4, 12), (2024, 4, 26))),
    },
    Once {
        name: "Zahnarztpraxis Lindenblatt",
        category: "Gesundheit und Apotheke",
        paid: Some((2023, 5, 19)),
        cents: 31_240,
        invoiced: Some(((2023, 5, 8), (2023, 5, 22))),
    },
    Once {
        name: "Zahnarztpraxis Lindenblatt",
        category: "Gesundheit und Apotheke",
        paid: Some((2024, 2, 23)),
        cents: 9_520,
        invoiced: Some(((2024, 2, 12), (2024, 2, 26))),
    },
    Once {
        name: "Zahnarztpraxis Lindenblatt",
        category: "Gesundheit und Apotheke",
        paid: None,
        cents: 21_860,
        invoiced: Some(((2025, 3, 27), (2025, 4, 24))),
    },
    Once {
        name: "Gartenbau Immergrün",
        category: "Miete und Wohnen",
        paid: None,
        cents: 48_500,
        invoiced: Some(((2025, 4, 2), (2025, 4, 30))),
    },
    Once {
        name: "Hausverwaltung Birkenring",
        category: "Miete und Wohnen",
        paid: None,
        cents: 23_675,
        invoiced: Some(((2025, 2, 20), (2025, 3, 6))),
    },
    Once {
        name: BOOKSHOP,
        category: "Bildung",
        paid: Some((2024, 3, 14)),
        cents: 4_990,
        invoiced: None,
    },
];

/// The craftsman and the bookshop whose payments carry a tax assignment.
pub const PAINTER: &str = "Malerbetrieb Farbklecks";
pub const BOOKSHOP: &str = "Fachbuchhandlung Seitenweise";
/// The labour of the painter's invoice, the part § 35a counts.
pub const PAINTER_LABOUR: i64 = 82_000;
