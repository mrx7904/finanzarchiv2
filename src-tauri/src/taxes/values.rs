//! The values the law fixes for a tax year, with where they come from and when they were checked.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct YearValues {
    pub arbeitnehmer_pauschbetrag: i64,
    /// Cents per kilometre of the one-way distance, for kilometres 1 to 20 and from 21.
    pub entfernung_first_20: i64,
    pub entfernung_from_21: i64,
    /// Highest Entfernungspauschale without an own car.
    pub entfernung_max_ohne_auto: i64,
    pub homeoffice_per_day: i64,
    pub homeoffice_max: i64,
    pub erstausbildung_max: i64,
    /// A donation up to this needs no Zuwendungsbestätigung.
    pub spende_vereinfacht: i64,
    /// Percent of the counted costs, and the highest reduction.
    pub haushalt_percent: i64,
    pub haushalt_max: i64,
    pub handwerker_percent: i64,
    pub handwerker_max: i64,
    pub source: &'static str,
    /// The values of another year taken over without a check of their own.
    pub taken_from: Option<i32>,
}

/// `None` for a year the app has no values for. 2023 and 2024 carry the values of 2025 and say so
/// (knowledge/decision-taxes.md).
pub fn year_values(year: i32) -> Option<YearValues> {
    match year {
        2023 | 2024 => Some(YearValues {
            source: "Werte wie 2025, nicht eigens geprüft",
            taken_from: Some(2025),
            ..COMMON
        }),
        2025 => Some(COMMON),
        2026 => Some(YearValues {
            entfernung_first_20: 38,
            source: "Steueränderungsgesetz 2025, Stand 31.10.2026",
            ..COMMON
        }),
        _ => None,
    }
}

const COMMON: YearValues = YearValues {
    arbeitnehmer_pauschbetrag: 123_000,
    entfernung_first_20: 30,
    entfernung_from_21: 38,
    entfernung_max_ohne_auto: 450_000,
    homeoffice_per_day: 600,
    homeoffice_max: 126_000,
    erstausbildung_max: 600_000,
    spende_vereinfacht: 30_000,
    haushalt_percent: 20,
    haushalt_max: 400_000,
    handwerker_percent: 20,
    handwerker_max: 120_000,
    source: "geprüft am 31.10.2026",
    taken_from: None,
};
