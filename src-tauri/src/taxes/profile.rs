//! What the owner says of a tax year that no document shows, and the two lump sums reckoned from it.

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};

use super::YearValues;

/// The kilometres of the one-way distance the first rate of a year holds for.
pub(crate) const KM_AT_THE_FIRST_RATE: i64 = 20;
const MAX_DAYS_OF_A_YEAR: i64 = 366;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Profile {
    pub commute_km: i64,
    pub commute_days: i64,
    pub own_car: bool,
    /// A tax-free Jobticket or a flat-taxed Fahrtkostenzuschuss, which lowers the Entfernungspauschale.
    pub employer_commute_cents: i64,
    pub homeoffice_days: i64,
}

/// A year the owner said nothing of has an own car and nothing else.
pub fn profile_of(conn: &Connection, year: i32) -> rusqlite::Result<Profile> {
    Ok(conn
        .query_row(
            "SELECT commute_km, commute_days, own_car, employer_commute_cents, homeoffice_days FROM tax_profiles WHERE year = ?1",
            [year],
            |row| {
                Ok(Profile {
                    commute_km: row.get(0)?,
                    commute_days: row.get(1)?,
                    own_car: row.get::<_, i64>(2)? != 0,
                    employer_commute_cents: row.get(3)?,
                    homeoffice_days: row.get(4)?,
                })
            },
        )
        .optional()?
        .unwrap_or(Profile {
            own_car: true,
            ..Profile::default()
        }))
}

pub fn set_profile(
    conn: &Connection,
    year: i32,
    profile: &Profile,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO tax_profiles (year, commute_km, commute_days, own_car, employer_commute_cents, homeoffice_days, changed_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT (year) DO UPDATE SET commute_km = excluded.commute_km, commute_days = excluded.commute_days,
           own_car = excluded.own_car, employer_commute_cents = excluded.employer_commute_cents,
           homeoffice_days = excluded.homeoffice_days, changed_at = excluded.changed_at",
        params![
            year,
            profile.commute_km.max(0),
            profile.commute_days.clamp(0, MAX_DAYS_OF_A_YEAR),
            i64::from(profile.own_car),
            profile.employer_commute_cents.max(0),
            profile.homeoffice_days.clamp(0, MAX_DAYS_OF_A_YEAR),
            now.to_string()
        ],
    )?;
    Ok(())
}

/// The Entfernungspauschale: one way, per day, by the year's rate, capped without an own car, less
/// what the employer paid towards the way, never below zero.
pub fn entfernungspauschale(profile: &Profile, values: &YearValues) -> i64 {
    let first = profile.commute_km.min(KM_AT_THE_FIRST_RATE) * values.entfernung_first_20;
    let rest = (profile.commute_km - KM_AT_THE_FIRST_RATE).max(0) * values.entfernung_from_21;
    let full = (first + rest) * profile.commute_days;
    let capped = if profile.own_car {
        full
    } else {
        full.min(values.entfernung_max_ohne_auto)
    };
    (capped - profile.employer_commute_cents).max(0)
}

pub fn homeoffice(profile: &Profile, values: &YearValues) -> i64 {
    (profile.homeoffice_days * values.homeoffice_per_day).min(values.homeoffice_max)
}
