//! The categories of the tax return and the groups they are summed in.

pub const SPENDE: &str = "spende";
pub const ERSTAUSBILDUNG: &str = "erstausbildung";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    Werbungskosten,
    Sonderausgaben,
    Belastungen,
    Haushalt,
    Handwerker,
}

impl Group {
    pub const ALL: [Group; 5] = [
        Group::Werbungskosten,
        Group::Sonderausgaben,
        Group::Belastungen,
        Group::Haushalt,
        Group::Handwerker,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Group::Werbungskosten => "Werbungskosten",
            Group::Sonderausgaben => "Sonderausgaben",
            Group::Belastungen => "Außergewöhnliche Belastungen",
            Group::Haushalt => "Haushaltsnahe Dienstleistungen (§ 35a)",
            Group::Handwerker => "Handwerkerleistungen (§ 35a)",
        }
    }
}

/// `elster` is the form and the section as ELSTER shows them as headings. No line numbers, they
/// move every year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Category {
    pub key: &'static str,
    pub label: &'static str,
    pub group: Group,
    pub elster: &'static str,
}

const fn category(
    key: &'static str,
    label: &'static str,
    group: Group,
    elster: &'static str,
) -> Category {
    Category {
        key,
        label,
        group,
        elster,
    }
}

pub const CATEGORIES: [Category; 20] = [
    category(
        "arbeitsmittel",
        "Arbeitsmittel",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Arbeitsmittel",
    ),
    category(
        "fortbildung",
        "Fortbildung und Studium",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Fortbildungskosten",
    ),
    category(
        "fachliteratur",
        "Fachliteratur",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Arbeitsmittel",
    ),
    category(
        "reisekosten",
        "Fahrten und Reisekosten",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Reisekosten",
    ),
    category(
        "bewerbung",
        "Bewerbung",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Weitere Werbungskosten",
    ),
    category(
        "berufsverband",
        "Gewerkschaft und Berufsverband",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Beiträge zu Berufsverbänden",
    ),
    category(
        "arbeitszimmer",
        "Arbeitszimmer",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Häusliches Arbeitszimmer",
    ),
    category(
        "umzug",
        "Beruflicher Umzug",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Weitere Werbungskosten",
    ),
    category(
        "doppelter_haushalt",
        "Doppelte Haushaltsführung",
        Group::Werbungskosten,
        "Anlage N · Mehraufwendungen für doppelte Haushaltsführung",
    ),
    category(
        "werbungskosten_sonstige",
        "Sonstige Werbungskosten",
        Group::Werbungskosten,
        "Anlage N · Werbungskosten · Weitere Werbungskosten",
    ),
    category(
        "erstausbildung",
        "Erstausbildung oder Erststudium",
        Group::Sonderausgaben,
        "Hauptvordruck · Sonderausgaben · Aufwendungen für die eigene erstmalige Berufsausbildung",
    ),
    category(
        "spende",
        "Spende oder Mitgliedsbeitrag",
        Group::Sonderausgaben,
        "Anlage Sonderausgaben · Zuwendungen",
    ),
    category(
        "kirchensteuer",
        "Kirchensteuer",
        Group::Sonderausgaben,
        "Anlage Sonderausgaben · Kirchensteuer",
    ),
    category(
        "vorsorge",
        "Versicherung und Vorsorge",
        Group::Sonderausgaben,
        "Anlage Vorsorgeaufwand",
    ),
    category(
        "kinderbetreuung",
        "Kinderbetreuung",
        Group::Sonderausgaben,
        "Anlage Kind · Kinderbetreuungskosten",
    ),
    category(
        "krankheit",
        "Krankheitskosten",
        Group::Belastungen,
        "Anlage Außergewöhnliche Belastungen · Krankheitskosten",
    ),
    category(
        "pflege",
        "Pflege und Betreuung",
        Group::Belastungen,
        "Anlage Außergewöhnliche Belastungen · Pflegekosten",
    ),
    category(
        "belastung_sonstige",
        "Sonstige Belastung",
        Group::Belastungen,
        "Anlage Außergewöhnliche Belastungen · Andere außergewöhnliche Belastungen",
    ),
    category(
        "haushaltsnah",
        "Haushaltsnahe Dienstleistung",
        Group::Haushalt,
        "Anlage Haushaltsnahe Aufwendungen · Haushaltsnahe Dienstleistungen",
    ),
    category(
        "handwerker",
        "Handwerkerleistung",
        Group::Handwerker,
        "Anlage Haushaltsnahe Aufwendungen · Handwerkerleistungen",
    ),
];

pub fn category_of(key: &str) -> Option<&'static Category> {
    CATEGORIES.iter().find(|category| category.key == key)
}
