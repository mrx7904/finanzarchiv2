//! The question to the model: what it learns of a party, the list of categories with a few
//! words on each, and what its answer is taken for.

use std::collections::BTreeMap;
use std::ops::RangeInclusive;

use jiff::civil::Date;
use rusqlite::Connection;
use serde_json::json;

use super::Context;
use super::rules::{FEES, in_direction, looks_like_fees};
use crate::money::Cents;
use crate::ollama::{LocalModel, ModelError, Question};

/// The answer of the model for a party no category fits.
const NONE_FITS: &str = "keine";
const MAX_KINDS: usize = 3;
const MAX_PURPOSES: usize = 6;
const MAX_LETTERS_OF_A_PURPOSE: usize = 90;
const MIN_BOOKINGS_OF_A_RHYTHM: usize = 3;
/// The days between two bookings of a rhythm, with the word the model reads for it.
const RHYTHMS: [(RangeInclusive<i32>, &str); 4] = [
    (26..=35, "monatlich"),
    (85..=95, "vierteljährlich"),
    (355..=375, "jährlich"),
    (5..=9, "wöchentlich"),
];

pub(super) const SYSTEM: &str = "Du ordnest Zahlungspartner eines deutschen Privathaushalts einer Kategorie zu. \
Wähle eine Kategorie der Liste, in der Richtung der Zahlungen (ein für Geld, das kommt, aus für Geld, das geht). \
Ein Geschäft, ein Restaurant, ein Händler oder ein Dienst bekommt die Kategorie, die am nächsten liegt, \
auch wenn der Name nur ungefähr zeigt, was dort gekauft wird. \
Eine Kartenzahlung (VISA, Mastercard oder girocard vor dem Namen) ist ein Einkauf in dem genannten Geschäft, \
auch im Ausland mit Kurs, nie eine Bankgebühr. \
Ein Händler mit gemischtem Sortiment oder ein Laden für Elektronik ist Einkäufe und Elektronik. \
Sonstige Ausgaben ist die letzte Wahl: nur für ein Geschäft, zu dem keine andere Kategorie passt, \
nie für ein Restaurant, einen Imbiss, ein Kino, einen Buchladen, ein Hotel, eine Fahrt oder einen Laden für Lebensmittel. \
Antworte keine nur für eine Privatperson (ein Vor- und Nachname), ein eigenes Konto \
oder einen Zahlungsdienst, dessen Empfänger unbekannt ist. Erfinde nichts.";

/// A few words on a category, for the model only. The window never shows them.
pub(super) fn hint(name: &str) -> &'static str {
    match name {
        "Gehalt und Lohn" => "Arbeitgeber, Lohn, Gehalt",
        "Rente und Sozialleistungen" => {
            "Rentenversicherung, Kindergeld, Familienkasse, Arbeitsagentur, Elterngeld"
        }
        "Erstattungen" => "Rückzahlungen, Steuererstattung, Erstattung einer Versicherung",
        "Zinsen und Erträge" => "Zinsen, Dividenden, Ausschüttungen",
        "Sonstige Einnahmen" => "Verkäufe, Geld von Privatpersonen",
        "Miete und Wohnen" => "Vermieter, Hausverwaltung, Nebenkosten, Wohnungsbaugenossenschaft",
        "Strom und Heizung" => "Stadtwerke, Energieversorger, Strom, Gas, Fernwärme",
        "Internet und Telefon" => "Telekom, Vodafone, O2, 1&1, Mobilfunk, Internet",
        "Versicherungen" => {
            "Haftpflicht, Hausrat, Kfz-Versicherung, Zusatzversicherung, Versicherer"
        }
        "Lebensmittel" => "Supermarkt, REWE, EDEKA, ALDI, LIDL, Kaufland, Netto, Penny",
        "Drogerie und Haushalt" => "dm, Rossmann, Müller, IKEA, Baumarkt, Haushaltswaren",
        "Restaurant und Café" => {
            "Restaurant, Café, Bar, Gaststätte, Imbiss, Raststätte, Lieferando, Bäckerei, Kantine"
        }
        "Auto und Tanken" => "Tankstelle, Werkstatt, Parken, Autowäsche, ADAC",
        "Bus und Bahn" => "Deutsche Bahn, Verkehrsverbund, Deutschlandticket, Nahverkehr",
        "Gesundheit und Apotheke" => "Apotheke, Arzt, Zahnarzt, Optiker, Physiotherapie",
        "Kleidung" => "Mode, Schuhe, Zalando, H&M, C&A, Peek & Cloppenburg, TK Maxx",
        "Einkäufe und Elektronik" => {
            "Amazon, Otto, eBay, Galaxus, MediaMarkt, Saturn, Apple Store, Elektronik, Versandhändler mit gemischtem Sortiment, Kaufhaus"
        }
        "Freizeit und Hobby" => {
            "Kino, Sport, Fitnessstudio, Spiele, Steam, Nintendo, Verein, Konzert"
        }
        "Reisen und Urlaub" => "Hotel, Airbnb, Flug, Reiseveranstalter, Ferienwohnung",
        "Abos und Medien" => {
            "Spotify, Netflix, Disney+, Apple, Google, Microsoft, Zeitung, Streaming, Software"
        }
        "Bildung" => "Hochschule, Studiengebühren, Kurs, Schule, Fachbücher",
        "Kinder" => "Kita, Kindergarten, Spielzeug, Babybedarf",
        "Geschenke und Spenden" => "Spende, Hilfsorganisation, gemeinnützig, Geschenk",
        "Steuern und Abgaben" => {
            "Finanzamt, Rundfunkbeitrag, Kfz-Steuer, Gemeinde, Gebühren der Behörden"
        }
        "Bankgebühren" => "Kontoführung, Kartengebühr, Entgelt der Bank",
        "Kredit und Tilgung" => "Darlehen, Kredit, Rate, Tilgung, Finanzierung",
        "Bargeld" => "Geldautomat, Bargeldauszahlung, Abhebung",
        "Sparen und Anlegen" => "Depot, Broker, Sparplan, Tagesgeld, ETF",
        "Sonstige Ausgaben" => "nur, wenn sonst keine Kategorie passt",
        _ => "",
    }
}

pub fn prompt(context: &Context, categories: &[(i64, String, String)]) -> String {
    let mut text = String::from("Kategorien:\n");
    for (_, name, direction) in categories {
        let hint = hint(name);
        let direction = if direction == "in" { "ein" } else { "aus" };
        if hint.is_empty() {
            text.push_str(&format!("- {name} ({direction})\n"));
        } else {
            text.push_str(&format!("- {name} ({direction}): {hint}\n"));
        }
    }
    // The name without the card word and the store number, which only mislead a small model.
    text.push_str(&format!("\nPartei: {}", shop_of(&context.name)));
    if by_card(context) {
        text.push_str("\nMit Karte bezahlt, also ein Einkauf in einem Geschäft");
    }
    text.push_str(&format!(
        "\nBuchungen: {} Ausgänge, {} Eingänge",
        context.outgoing, context.incoming
    ));
    if let Some((cents, times)) = context.typical {
        text.push_str(&format!(", meist {cents} ({times}-mal)"));
    }
    if let Some(rhythm) = context.rhythm {
        text.push_str(&format!(", {rhythm}"));
    }
    if !context.kinds.is_empty() {
        text.push_str(&format!("\nArten: {}", context.kinds.join(", ")));
    }
    if !context.purposes.is_empty() {
        text.push_str("\nVerwendungszwecke:");
        for purpose in &context.purposes {
            text.push_str(&format!("\n- {purpose}"));
        }
    }
    if !context.senders.is_empty() {
        text.push_str(&format!("\nBelege von: {}", context.senders.join(", ")));
    }
    text
}

/// Asks the model for the category of a party: `Ok(None)` when none fits.
pub fn ask(
    model: &dyn LocalModel,
    context: &Context,
    categories: &[(i64, String, String)],
) -> Result<Option<i64>, ModelError> {
    let mut names: Vec<&str> = categories
        .iter()
        .map(|(_, name, _)| name.as_str())
        .collect();
    names.push(NONE_FITS);
    let schema = json!({
        "type": "object",
        "properties": { "category": { "type": "string", "enum": names } },
        "required": ["category"],
    });
    let answer = model.ask(&Question {
        system: SYSTEM,
        prompt: &prompt(context, categories),
        schema: &schema,
        images: &[],
    })?;
    let chosen = chosen_in(&answer, categories)?;
    // A purchase by card, also abroad with its rate of exchange, is no fee of the bank.
    if chosen == FEES && !looks_like_fees(&context.name, &context.purposes) {
        return Ok(None);
    }
    // Only a category in the direction of most bookings is taken.
    Ok(in_direction(&chosen, context.incoming > context.outgoing, categories).flatten())
}

/// The name a reply chose: a category of the list or "keine". A reply that is no JSON or names
/// neither is no answer, so the party waits to be asked again and is never taken as "keine".
fn chosen_in(answer: &str, categories: &[(i64, String, String)]) -> Result<String, ModelError> {
    let answer: serde_json::Value =
        serde_json::from_str(answer).map_err(|_| ModelError::BadAnswer("kein JSON".into()))?;
    let chosen = answer["category"]
        .as_str()
        .ok_or_else(|| ModelError::BadAnswer("keine Kategorie".into()))?;
    if chosen != NONE_FITS && !categories.iter().any(|(_, name, _)| name == chosen) {
        return Err(ModelError::BadAnswer(
            "eine Kategorie, die es nicht gibt".into(),
        ));
    }
    Ok(chosen.to_owned())
}

/// The name of a shop without what a card payment puts around it, in the case the bank printed:
/// "VISA BEISPIEL BISTRO 01234" is "BEISPIEL BISTRO". `parties::shop_name` decides what
/// goes, the words that stay keep their case.
pub(crate) fn shop_of(name: &str) -> String {
    let shop = crate::parties::shop_name(name);
    let wanted: Vec<&str> = shop.split_whitespace().collect();
    let words: Vec<&str> = name.split_whitespace().collect();
    if wanted.is_empty() || wanted.len() > words.len() {
        return name.trim().to_owned();
    }
    words
        .windows(wanted.len())
        .find(|window| {
            window
                .iter()
                .zip(&wanted)
                .all(|(word, lower)| word.to_lowercase() == *lower)
        })
        .map_or(shop.clone(), |window| window.join(" "))
}

/// Whether a party's bookings are payments by card: its name had a card word or a store number
/// around it, or the kind of its bookings names a card.
fn by_card(context: &Context) -> bool {
    let name: Vec<String> = context
        .name
        .split_whitespace()
        .map(str::to_lowercase)
        .collect();
    crate::parties::shop_name(&context.name) != name.join(" ")
        || context.kinds.iter().any(|kind| {
            let kind = kind.to_lowercase();
            ["karte", "card"].iter().any(|word| kind.contains(word))
        })
}

/// What the model learns of a party, from its bookings that count and its documents.
pub fn context_of(conn: &Connection, party: i64) -> rusqlite::Result<Context> {
    let name: String =
        conn.query_row("SELECT name FROM parties WHERE id = ?1", [party], |row| {
            row.get(0)
        })?;
    let bookings = bookings_of(conn, party)?;
    // A stored day that is none tells no rhythm.
    let days: Vec<Date> = bookings
        .iter()
        .filter_map(|booking| booking.day.parse().ok())
        .collect();
    let (kinds, purposes) = latest_words(&bookings);
    let directions = Directions::of(&bookings);
    Ok(Context {
        party,
        name,
        outgoing: directions.outgoing,
        incoming: directions.incoming,
        typical: typical(&bookings),
        rhythm: rhythm(&days),
        kinds,
        purposes,
        senders: senders(conn, party)?,
    })
}

/// How many bookings of a party that count took money out and how many brought it in. An amount
/// of 0 did neither.
pub(super) struct Directions {
    outgoing: u32,
    incoming: u32,
}

impl Directions {
    fn of(bookings: &[Booked]) -> Self {
        Self {
            outgoing: how_many(bookings, |cents| cents < 0),
            incoming: how_many(bookings, |cents| cents > 0),
        }
    }

    pub(super) fn mostly_incoming(&self) -> bool {
        self.incoming > self.outgoing
    }
}

pub(super) fn directions_of(conn: &Connection, party: i64) -> rusqlite::Result<Directions> {
    Ok(Directions::of(&bookings_of(conn, party)?))
}

struct Booked {
    day: String,
    cents: i64,
    kind: String,
    purpose: String,
}

/// Oldest first.
fn bookings_of(conn: &Connection, party: i64) -> rusqlite::Result<Vec<Booked>> {
    conn.prepare("SELECT day, amount_cents, kind, purpose FROM bookings WHERE party_id = ?1 AND replaced_by IS NULL ORDER BY day")?
        .query_map([party], |row| {
            Ok(Booked {
                day: row.get(0)?,
                cents: row.get(1)?,
                kind: row.get(2)?,
                purpose: row.get(3)?,
            })
        })?
        .collect()
}

fn how_many(bookings: &[Booked], counts: impl Fn(i64) -> bool) -> u32 {
    // More bookings than the type holds are told as the most it holds.
    u32::try_from(
        bookings
            .iter()
            .filter(|booking| counts(booking.cents))
            .count(),
    )
    .unwrap_or(u32::MAX)
}

/// The most frequent amount and how often it came, of two as frequent the smaller one.
fn typical(bookings: &[Booked]) -> Option<(Cents, u32)> {
    let mut amounts: BTreeMap<i64, u32> = BTreeMap::new();
    for booking in bookings {
        *amounts.entry(booking.cents).or_default() += 1;
    }
    amounts
        .iter()
        .max_by_key(|(cents, times)| (**times, -cents.abs()))
        .map(|(cents, times)| (Cents::new(*cents), *times))
}

/// The kinds and the purposes of the latest bookings, each once, the newest first.
fn latest_words(bookings: &[Booked]) -> (Vec<String>, Vec<String>) {
    let mut kinds: Vec<String> = Vec::new();
    let mut purposes: Vec<String> = Vec::new();
    for booking in bookings.iter().rev() {
        if !kinds.contains(&booking.kind) && kinds.len() < MAX_KINDS {
            kinds.push(booking.kind.clone());
        }
        let purpose = trimmed(&booking.purpose, MAX_LETTERS_OF_A_PURPOSE);
        if !purpose.is_empty() && !purposes.contains(&purpose) && purposes.len() < MAX_PURPOSES {
            purposes.push(purpose);
        }
    }
    (kinds, purposes)
}

fn senders(conn: &Connection, party: i64) -> rusqlite::Result<Vec<String>> {
    conn.prepare(
        "SELECT DISTINCT v.value FROM field_values v JOIN documents d ON d.id = v.document_id
         WHERE d.party_id = ?1 AND v.field IN ('sender', 'employer') LIMIT 3",
    )?
    .query_map([party], |row| row.get(0))?
    .collect()
}

/// The rhythm the days between the bookings keep, by the gap in the middle of all, in the word
/// the model reads.
fn rhythm(days: &[Date]) -> Option<&'static str> {
    if days.len() < MIN_BOOKINGS_OF_A_RHYTHM {
        return None;
    }
    let mut gaps: Vec<i32> = days
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).get_days())
        .collect();
    gaps.sort_unstable();
    let middle = gaps[gaps.len() / 2];
    RHYTHMS
        .iter()
        .find(|(days, _)| days.contains(&middle))
        .map(|(_, word)| *word)
}

fn trimmed(text: &str, at_most: usize) -> String {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(at_most).collect()
}

#[cfg(test)]
mod tests;
