//! The categories by the model on invented parties: how many it put right. Within the GPU budget, the model unloaded
//! after.

use std::path::Path;

use finanzarchiv2_lib::categorize;
use finanzarchiv2_lib::money::Cents;
use finanzarchiv2_lib::ollama;
use finanzarchiv2_lib::parties::DEFAULT_CATEGORIES;
use serde_json::json;

use crate::open::MODEL_BUDGET;
use crate::tally::{Tallies, count, report, write};

/// A party with the category it belongs to. "keine" is the right answer for a payment service and a private person.
struct InventedParty {
    name: &'static str,
    /// Negative for money out.
    typical_cents: i64,
    bookings: u32,
    rhythm: Option<&'static str>,
    purposes: &'static [&'static str],
    category: &'static str,
}

/// A category as the model is offered it: its id, its name and its direction.
type Offered = (i64, String, String);

pub fn measure_categories(model_name: &str, out: &Path) {
    let Ok(model) = ollama::Ollama::from_env(model_name) else {
        eprintln!("Ollama ist nicht erreichbar");
        std::process::exit(1);
    };
    let categories: Vec<Offered> = DEFAULT_CATEGORIES
        .iter()
        .enumerate()
        .map(|(at, (name, direction))| {
            (
                i64::try_from(at).unwrap_or(0),
                (*name).to_owned(),
                (*direction).to_owned(),
            )
        })
        .collect();
    let started = std::time::Instant::now();
    let mut tallies = Tallies::new();
    let mut wrong: Vec<String> = Vec::new();
    for party in INVENTED_PARTIES {
        if started.elapsed() > MODEL_BUDGET {
            break;
        }
        let chosen = if categorize::payment_service(party.name) {
            Ok(None)
        } else {
            categorize::ask(&model, &context_of(party), &categories)
        };
        let got = match chosen {
            Ok(Some(id)) => categories
                .iter()
                .find(|(at, _, _)| *at == id)
                .map_or("?".to_owned(), |(_, name, _)| name.clone()),
            Ok(None) => "keine".to_owned(),
            Err(error) => format!("Fehler: {error}"),
        };
        count(&mut tallies, "categories", got == party.category);
        if got != party.category {
            wrong.push(format!("{}: {got} statt {}", party.name, party.category));
        }
    }
    // The answers are counted, whatever becomes of the model after.
    let _ = model.unload();
    let mut result = report("categories", &tallies);
    result["reader"] = json!("categories");
    result["wrong"] = json!(wrong);
    result["seconds"] = json!(started.elapsed().as_secs());
    for line in &wrong {
        println!("  falsch: {line}");
    }
    println!("  {} s", started.elapsed().as_secs());
    write(&out.join("categories.json"), &result);
}

/// What the model is told of a party, as the core tells it of a party of the archive.
fn context_of(party: &InventedParty) -> categorize::Context {
    let out = party.typical_cents < 0;
    categorize::Context {
        party: 0,
        name: party.name.to_owned(),
        outgoing: if out { party.bookings } else { 0 },
        incoming: if out { 0 } else { party.bookings },
        typical: Some((Cents::new(party.typical_cents), party.bookings)),
        rhythm: party.rhythm,
        kinds: vec![if out {
            "Lastschrift".into()
        } else {
            "Gutschrift".into()
        }],
        purposes: party
            .purposes
            .iter()
            .map(|purpose| (*purpose).to_owned())
            .collect(),
        senders: Vec::new(),
    }
}

const INVENTED_PARTIES: &[InventedParty] = &[
    InventedParty {
        name: "Beispiel Software GmbH",
        typical_cents: 385_000,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Gehalt 03/2026", "Lohn und Gehalt"],
        category: "Gehalt und Lohn",
    },
    InventedParty {
        name: "Deutsche Rentenversicherung",
        typical_cents: 120_000,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Rente"],
        category: "Rente und Sozialleistungen",
    },
    InventedParty {
        name: "Familienkasse",
        typical_cents: 25_500,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Kindergeld KG123"],
        category: "Rente und Sozialleistungen",
    },
    InventedParty {
        name: "Finanzamt Musterstadt",
        typical_cents: 48_200,
        bookings: 1,
        rhythm: None,
        purposes: &["Erstattung ESt 2025"],
        category: "Erstattungen",
    },
    InventedParty {
        name: "Beispielbank Tagesgeld",
        typical_cents: 412,
        bookings: 4,
        rhythm: Some("vierteljährlich"),
        purposes: &["Zinsen"],
        category: "Zinsen und Erträge",
    },
    InventedParty {
        name: "Wohnbau Musterstadt eG",
        typical_cents: -78_000,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Miete Wohnung 3", "Nutzungsgebühr"],
        category: "Miete und Wohnen",
    },
    InventedParty {
        name: "Stadtwerke Musterstadt",
        typical_cents: -8_500,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Abschlag Strom Gas Vertragskonto 123"],
        category: "Strom und Heizung",
    },
    InventedParty {
        name: "Telekom Deutschland",
        typical_cents: -4_495,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Festnetz Internet Rechnung"],
        category: "Internet und Telefon",
    },
    InventedParty {
        name: "Beispiel Versicherung AG",
        typical_cents: -6_210,
        bookings: 1,
        rhythm: Some("jährlich"),
        purposes: &["Haftpflicht Beitrag 2026"],
        category: "Versicherungen",
    },
    InventedParty {
        name: "REWE Markt GmbH",
        typical_cents: -3_412,
        bookings: 40,
        rhythm: Some("wöchentlich"),
        purposes: &["REWE SAGT DANKE"],
        category: "Lebensmittel",
    },
    InventedParty {
        name: "ALDI SUED",
        typical_cents: -2_105,
        bookings: 25,
        rhythm: None,
        purposes: &["ALDI SUED Filiale 123"],
        category: "Lebensmittel",
    },
    InventedParty {
        name: "dm-drogerie markt",
        typical_cents: -1_850,
        bookings: 10,
        rhythm: None,
        purposes: &["dm Filiale"],
        category: "Drogerie und Haushalt",
    },
    InventedParty {
        name: "Lieferando",
        typical_cents: -2_990,
        bookings: 8,
        rhythm: None,
        purposes: &["Lieferando Bestellung"],
        category: "Restaurant und Café",
    },
    InventedParty {
        name: "ARAL Station",
        typical_cents: -6_820,
        bookings: 14,
        rhythm: None,
        purposes: &["ARAL Tankstelle"],
        category: "Auto und Tanken",
    },
    InventedParty {
        name: "DB Fernverkehr AG",
        typical_cents: -4_990,
        bookings: 3,
        rhythm: None,
        purposes: &["Fahrkarte Online"],
        category: "Bus und Bahn",
    },
    InventedParty {
        name: "Deutschlandticket Musterverkehr",
        typical_cents: -5_800,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["D-Ticket Abo"],
        category: "Bus und Bahn",
    },
    InventedParty {
        name: "Apotheke am Markt",
        typical_cents: -1_299,
        bookings: 4,
        rhythm: None,
        purposes: &["Apotheke"],
        category: "Gesundheit und Apotheke",
    },
    InventedParty {
        name: "Zalando SE",
        typical_cents: -7_995,
        bookings: 3,
        rhythm: None,
        purposes: &["Zalando Bestellung"],
        category: "Kleidung",
    },
    InventedParty {
        name: "Valve Steam",
        typical_cents: -1_999,
        bookings: 5,
        rhythm: None,
        purposes: &["STEAM PURCHASE"],
        category: "Freizeit und Hobby",
    },
    InventedParty {
        name: "FitX Deutschland",
        typical_cents: -1_999,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Mitgliedsbeitrag"],
        category: "Freizeit und Hobby",
    },
    InventedParty {
        name: "Airbnb Payments",
        typical_cents: -45_000,
        bookings: 1,
        rhythm: None,
        purposes: &["Airbnb Buchung"],
        category: "Reisen und Urlaub",
    },
    InventedParty {
        name: "Spotify AB",
        typical_cents: -1_099,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Spotify Premium"],
        category: "Abos und Medien",
    },
    InventedParty {
        name: "Netflix International",
        typical_cents: -1_399,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Netflix"],
        category: "Abos und Medien",
    },
    InventedParty {
        name: "Beispiel Hochschule",
        typical_cents: -120_000,
        bookings: 2,
        rhythm: None,
        purposes: &["Semesterbeitrag", "Studiengebühr"],
        category: "Bildung",
    },
    InventedParty {
        name: "Aktion Deutschland Hilft",
        typical_cents: -5_000,
        bookings: 2,
        rhythm: None,
        purposes: &["Spende"],
        category: "Geschenke und Spenden",
    },
    InventedParty {
        name: "Beitragsservice ARD ZDF",
        typical_cents: -5_508,
        bookings: 4,
        rhythm: Some("vierteljährlich"),
        purposes: &["Rundfunkbeitrag"],
        category: "Steuern und Abgaben",
    },
    InventedParty {
        name: "Beispielbank eG",
        typical_cents: -695,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Kontoführungsentgelt"],
        category: "Bankgebühren",
    },
    InventedParty {
        name: "Geldautomat Sparkasse",
        typical_cents: -10_000,
        bookings: 6,
        rhythm: None,
        purposes: &["Auszahlung GA"],
        category: "Bargeld",
    },
    InventedParty {
        name: "Beispiel Broker",
        typical_cents: -20_000,
        bookings: 12,
        rhythm: Some("monatlich"),
        purposes: &["Sparplan ETF"],
        category: "Sparen und Anlegen",
    },
    InventedParty {
        name: "PayPal Europe",
        typical_cents: -2_399,
        bookings: 30,
        rhythm: None,
        purposes: &["PayPal Einkauf"],
        category: "keine",
    },
    InventedParty {
        name: "Max Muster",
        typical_cents: -2_000,
        bookings: 1,
        rhythm: None,
        purposes: &["Danke fürs Essen"],
        category: "keine",
    },
];
