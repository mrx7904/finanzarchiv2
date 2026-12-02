//! Categories by the model (#43, FA-46): every party without a category gets one of the archive's
//! categories, or none, from the local model. A category the owner chose is never changed
//! (`parties.category_by`), and a party is asked once.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use jiff::Timestamp;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::archive::Opened;
use crate::money::Cents;
use crate::ollama::{LocalModel, ModelError, Question};

/// What the model learns of a party.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Context {
    pub party: i64,
    pub name: String,
    pub outgoing: u32,
    pub incoming: u32,
    /// The most frequent amount and how often it came.
    pub typical: Option<(Cents, u32)>,
    pub rhythm: Option<&'static str>,
    pub kinds: Vec<String>,
    pub purposes: Vec<String>,
    pub senders: Vec<String>,
}

/// A few words on a category, for the model only. The window never shows them.
fn hint(name: &str) -> &'static str {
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

const SYSTEM: &str = "Du ordnest Zahlungspartner eines deutschen Privathaushalts einer Kategorie zu. \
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

/// Well-known names and general words of a trade and the category they always mean (#100, #111): a
/// rule before the model, so a small model cannot give a supermarket another category. Each is
/// compared at the start of a word of the party's name, lower case, and the longest one found wins
/// ("amazon digital" over "amazon", "aldi talk" over "aldi"). A word ending in a space ends there,
/// also at the end of the name, so "gastro " is never "gastroenterologie".
const RULES: &[(&str, &[&str])] = &[
    (
        "Lebensmittel",
        &[
            "rewe",
            "aldi",
            "lidl",
            "edeka",
            "penny",
            "kaufland",
            "norma",
            "tegut",
            "globus",
            "alnatura",
            "denns",
            "netto marken",
            "marktkauf",
            "famila",
            "nahkauf",
            "metzgerei",
            "fleischerei",
            "getränkemarkt",
            "confiserie",
            "chocolaterie",
            "hussel",
            "hellofresh",
            "frischecenter",
            "frischemarkt",
            "supermarkt",
            "hofladen",
            "bioladen",
            "feinkost",
            "wochenmarkt",
            "markthalle",
            "asia shop",
            "asia markt",
            "asiamarkt",
        ],
    ),
    (
        "Drogerie und Haushalt",
        &[
            "dm-drogerie",
            "dm drogerie",
            "drogerie",
            "rossmann",
            "budni",
            "ikea",
            "hornbach",
            "bauhaus",
            "toom",
            "obi ",
            "hagebau",
            "baumarkt",
            "jysk",
            "xxxlutz",
            "tedi ",
            "woolworth",
            "dyson",
            "nanu-nana",
            "butlers",
            "möbel",
            "büromöbel",
            "haushaltswaren",
        ],
    ),
    (
        "Restaurant und Café",
        &[
            "mcdonald",
            "burger king",
            "burgerking",
            "kfc",
            "subway",
            "starbucks",
            "lieferando",
            "takeaway.com",
            "wolt",
            "kebap",
            "kebab",
            "döner",
            "doener",
            "pizza",
            "sushi",
            "restaurant",
            "ristorante",
            "trattoria",
            "osteria",
            "taverna",
            "bistro",
            "café",
            "cafe",
            "eiscafe",
            "eiscafé",
            "eisdiele",
            "coffee",
            "imbiss",
            "gastro ",
            "gastronomie",
            "gaststätte",
            "gasthaus",
            "gasthof",
            "brauhaus",
            "brauerei",
            "augustiner",
            "bar ",
            "raststätte",
            "rasts ",
            "rasthof",
            "autogrill",
            "bäckerei",
            "baeckerei",
            "backwerk",
            "kantine",
            "mensa ",
            "vapiano",
            "nordsee",
            "dürüm",
            "ramen",
            "noodle",
            "steakhouse",
            "tapas",
            "taqueria",
            "mexican",
            "cantina",
            "falafel",
            "curry",
            "wok ",
            "thai ",
            "dim sum",
            "biergarten",
            "kneipe",
            "pub ",
            "konditorei",
            "patisserie",
            "uber eats",
        ],
    ),
    (
        "Auto und Tanken",
        &[
            "aral",
            "shell",
            "esso",
            "totalenergies",
            "avia",
            "agip",
            "tankstelle",
            "carwash",
            "waschstraße",
            "easypark",
            "parkhaus",
            "parkplatz",
            "tiefgarage",
            "apcoa",
            "contipark",
            "adac",
            "a.t.u",
            "dekra",
        ],
    ),
    (
        "Bus und Bahn",
        &[
            "db vertrieb",
            "db fernverkehr",
            "deutsche bahn",
            "bahncard",
            "flixbus",
            "flixtrain",
            "logpay",
            "nahverkehr",
            "verkehrsbetriebe",
            "verkehrsverbund",
            "deutschlandticket",
            "jizdne",
            "jízdné",
            "taxi",
            "voi technology",
            "uber ",
            "uber payments",
            "bolt ",
            "free now",
            "freenow",
            "lime ",
        ],
    ),
    (
        "Abos und Medien",
        &[
            "spotify",
            "netflix",
            "disney",
            "dazn",
            "audible",
            "youtube",
            "anthropic",
            "openai",
            "apple services",
            "apple.com bill",
            "itunes",
            "wh smith",
            "whs germany",
            "google play",
            "amazon digital",
            "amazon media",
            "amazon prime",
            "prime video",
            "microsoft",
            "adobe",
            "dropbox",
            "sky deutschland",
            "waipu",
            "zattoo",
            "hetzner",
            "strato",
            "ionos",
            "github",
            "jetbrains",
            "google ",
        ],
    ),
    (
        "Freizeit und Hobby",
        &[
            "steam",
            "steampowered",
            "valve",
            "nintendo",
            "playstation",
            "wargaming",
            "cineplex",
            "kinopolis",
            "kino",
            "fitness",
            "eventim",
            "ticketmaster",
            "museum",
            "schwimmbad",
            "freibad",
            "hallenbad",
            "therme",
            "bowling",
            "boulder",
            "kletterhalle",
            "filmpalast",
            "filmtheater",
            "lichtspiel",
            "cinema",
            "cinestar",
            "freizeitpark",
            "trampolin",
            "minigolf",
            "escape room",
            "zoo ",
            "tierpark",
            "buchhandlung",
            "bücher",
            "thalia deutschland",
            "thalia.de",
            "hugendubel",
            "mayersche",
            "decathlon",
        ],
    ),
    (
        "Internet und Telefon",
        &[
            "telekom",
            "vodafone",
            "telefonica",
            "e-plus",
            "congstar",
            "1&1",
            "aldi talk",
            "lidl connect",
            "freenet",
            "klarmobil",
        ],
    ),
    (
        "Kleidung",
        &[
            "h+m",
            "h&m",
            "zara",
            "primark",
            "zalando",
            "about you",
            "c&a",
            "c+a",
            "peek & cloppenburg",
            "peek&cloppenburg",
            "peek und cloppenburg",
            "p+c",
            "p&c",
            "tk maxx",
            "tkmaxx",
            "deichmann",
            "snipes",
            "esprit",
            "s.oliver",
            "new yorker",
            "uniqlo",
            "bershka",
            "hollister",
            "breuninger",
            "takko",
            "ernsting",
            "foot locker",
            "schuhe",
            "schuhhaus",
            "modehaus",
            "adidas",
            "nike ",
            "puma ",
            "jack wolfskin",
        ],
    ),
    (
        "Gesundheit und Apotheke",
        &[
            "apotheke",
            "zahnarzt",
            "arztpraxis",
            "docmorris",
            "optik",
            "optiker",
            "fielmann",
            "physiotherap",
            "sanitätshaus",
            "klinik",
            "krankenhaus",
        ],
    ),
    (
        "Sparen und Anlegen",
        &["sparen", "union investment", "sparplan"],
    ),
    (
        "Bildung",
        &[
            "hochschule",
            "fachhochschule",
            "universität",
            "volkshochschule",
            "verlag",
            "fachbuch",
        ],
    ),
    (
        "Reisen und Urlaub",
        &[
            "hotel",
            "hostel",
            "jugendherberge",
            "airbnb",
            "booking.com",
            "ferienwohnung",
            "lufthansa",
            "sixt gmbh",
            "sixt se",
            "sixt rent",
            "europcar",
            "avis ",
            "mietwagen",
            "autovermietung",
            "rent a car",
            "car rental",
            "rentalcars",
            "resort",
            "eurowings",
            "ryanair",
            "easyjet",
            "expedia",
        ],
    ),
    (
        "Kinder",
        &["kita ", "kindergarten", "kindertagesstätte", "spielwaren"],
    ),
    (
        "Geschenke und Spenden",
        &[
            "unicef",
            "ärzte ohne grenzen",
            "aerzte ohne grenzen",
            "greenpeace",
            "welthungerhilfe",
            "sos-kinderdorf",
            "aktion deutschland hilft",
        ],
    ),
    ("Bargeld", &["geldautomat", "bargeld"]),
    (
        crate::parties::SHOPPING,
        &[
            "amazon",
            "amzn",
            "galaxus",
            "digitec",
            "mms e-commerce",
            "mediamarktsaturn",
            "otto gmbh",
            "otto (gmbh",
            "alternate gmbh",
            "mindfactory",
            "ebay",
            "mediamarkt",
            "media markt",
            "saturn",
            "apple.com",
            "apple store",
            "bose gmbh",
            "bose gesellschaft",
            "conrad electronic",
            "cyberport",
            "notebooksbilliger",
            "galeria",
            "tchibo",
        ],
    ),
];

/// The verdict of a rule for a category in a direction: `Some(None)` when it does not fit the
/// direction, `None` (no verdict) when the owner removed it (#147), so the model is asked instead.
fn in_direction(
    category: &str,
    incoming: bool,
    categories: &[(i64, String, String)],
) -> Option<Option<i64>> {
    let wanted = if incoming { "in" } else { "out" };
    if !categories.iter().any(|(_, name, _)| name == category) {
        return None;
    }
    Some(
        categories
            .iter()
            .find(|(_, name, direction)| name == category && direction == wanted)
            .map(|(id, _, _)| *id),
    )
}

/// Whether a lowered text holds a word at the start of one of its words. A word ending in a space
/// ends there, and the end of the text counts as a space.
fn holds(lower: &str, word: &str) -> bool {
    crate::readers::parse::has_label(&format!("{lower} "), word)
}

/// A name or a word of a rule as the rules compare them (#116): lower case, the umlauts written
/// out, so a bank's spelling without them ("Beispiel Dueruem") finds "dürüm".
fn folded(text: &str) -> String {
    text.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}

/// Words of the rules that are also names of persons (#147): they count only as a whole word, so
/// "Aldinger" is no Aldi and "Wolters" no Wolt, while "ALDI-SUED" still is.
const ALSO_NAMES: &[&str] = &[
    "aldi", "norma", "wolt", "shell", "zara", "cafe", "café", "toom", "esso", "avia", "takko",
    "denns", "hussel", "budni", "tegut", "famila", "globus",
];

/// Whether a lowered text holds a word as a whole word: no letter or digit before or after it.
fn whole(lower: &str, word: &str) -> bool {
    lower.match_indices(word).any(|(at, found)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + found.len()..].chars().next();
        before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric())
    })
}

/// A folded text without its spaces.
fn squeezed(folded: &str) -> String {
    folded.split_whitespace().collect()
}

/// The least length of a word of a rule that is also found inside a name whose spaces are taken
/// out (#116): long enough that it names its trade inside another word.
const SQUEEZED_LEAST: usize = 7;

/// Whether a folded name holds a word of a rule: at the start of one of its words, or, for a long
/// word without an end of its own, anywhere in the name without spaces, as a statement prints a
/// name with a space torn into a word ("Beispiel Filmp alast") or a trade joined to the name
/// ("Beispielapotheke").
fn named(folded_name: &str, squeezed_name: &str, word: &str) -> bool {
    let word = folded(word);
    if ALSO_NAMES.contains(&word.as_str()) {
        return whole(folded_name, &word);
    }
    holds(folded_name, &word)
        || (!word.ends_with(' ')
            && word.chars().count() >= SQUEEZED_LEAST
            && squeezed_name.contains(&squeezed(&word)))
}

/// The category a rule gives a name, when one does: `Some(None)` when the rule's category does not
/// fit the direction of the party's bookings (money saved that comes in on the savings account),
/// so neither the rule nor the model gives one.
pub fn by_rule(
    name: &str,
    incoming: bool,
    categories: &[(i64, String, String)],
) -> Option<Option<i64>> {
    // The settlements of a credit card sum purchases of every kind: no category, no question; the
    // fees of a bank are its fees (#105).
    if name == crate::parties::CARD_SETTLEMENT {
        return Some(None);
    }
    if name == crate::parties::BANK_FEE {
        return in_direction(FEES, false, categories);
    }
    let folded = folded(name);
    let squeezed = squeezed(&folded);
    let (category, _) = RULES
        .iter()
        .flat_map(|(category, words)| words.iter().map(move |word| (*category, *word)))
        .filter(|(_, word)| named(&folded, &squeezed, word))
        .max_by_key(|(_, word)| word.len())?;
    in_direction(category, incoming, categories)
}

/// The category of money taken from a cash machine.
const CASH: &str = "Bargeld";

/// The words of a booking that name a cash machine (#111): "GAA <place>/…" of a bank's own
/// machine, "Bargeldauszahlung", "Auszahlung GA".
const CASH_MACHINE: &[&str] = &[
    "gaa ",
    "geldautomat",
    "bargeld",
    "barauszahlung",
    "bareinzahlung",
    "auszahlung ga ",
];

/// Whether most bookings of a party name a cash machine (#111): a bank's own machine stands under
/// the bank's name, and only its purposes tell.
pub fn cash_machine(conn: &Connection, party: i64) -> rusqlite::Result<bool> {
    let texts: Vec<String> = conn
        .prepare(
            "SELECT kind || ' ' || purpose FROM bookings WHERE party_id = ?1 AND replaced_by IS NULL",
        )?
        .query_map([party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let named = texts
        .iter()
        .filter(|text| {
            let lower = text.to_lowercase();
            CASH_MACHINE.iter().any(|word| holds(&lower, word))
        })
        .count();
    Ok(named * 2 > texts.len())
}

/// The category a rule gives a party: by its name, else by the purposes of a cash machine, in the
/// direction of most of its bookings, as `by_rule` says it.
pub fn rule_of(
    conn: &Connection,
    party: i64,
    name: &str,
    incoming: bool,
    categories: &[(i64, String, String)],
) -> rusqlite::Result<Option<Option<i64>>> {
    if let Some(chosen) = by_rule(name, incoming, categories) {
        return Ok(Some(chosen));
    }
    if cash_machine(conn, party)? {
        return Ok(in_direction(CASH, incoming, categories));
    }
    Ok(None)
}

/// The category of a bank's fees, which the model gives a party only where it looks like a bank or a fee.
const FEES: &str = "Bankgebühren";

/// Whether a party looks like a bank or its bookings like fees, so "Bankgebühren" may fit (#105).
fn looks_like_fees(name: &str, purposes: &[String]) -> bool {
    let words = [
        "bank",
        "sparkasse",
        "entgelt",
        "gebühr",
        "kontoführung",
        "zinsen",
    ];
    std::iter::once(name)
        .chain(purposes.iter().map(String::as_str))
        .map(str::to_lowercase)
        .any(|text| words.iter().any(|word| text.contains(word)))
}

/// Payment services: their payee tells the category, never their own name. "amazon pay " ends with
/// its word: "Amazon Pay" pays other shops, while "Amazon Payments Europe" collects for Amazon's
/// own shop and is that shop (#111). The processors of card payments at a till are services too
/// (#116): a bank prints "DZ BANK AG", "PAYONE GmbH" or only "Lastschrift aus Kartenzahlung" as
/// the other side and the shop in the purpose.
const PAYMENT_SERVICES: &[&str] = &[
    "paypal",
    "klarna",
    "amazon pay ",
    "sofort",
    "giropay",
    "apple pay",
    "google pay",
    "stripe",
    "adyen",
    "mollie",
    "dz bank",
    "payone",
    "concardis",
    "nexi ",
    "worldline",
    "sumup",
    "lastschrift aus kartenzahlung",
];

/// Whether a party is a payment service, which gets no category of its own.
pub fn payment_service(name: &str) -> bool {
    let name = format!("{} ", name.to_lowercase());
    // At the start of a word, never inside one (#147): "Kamollie" is no Mollie.
    PAYMENT_SERVICES.iter().any(|service| holds(&name, service))
}

/// The name of a shop without what a card payment puts around it, in the case the bank printed
/// (#111): "VISA BEISPIEL BISTRO 01234" is "BEISPIEL BISTRO". `parties::shop_name` decides what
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

/// The question for one party.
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
    // The name without the card word and the store number, which only mislead a small model (#111).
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
    names.push("keine");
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
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
    let chosen = answer["category"].as_str().unwrap_or("keine");
    // Code checks what it can: the direction of the category is the one of most bookings.
    let wanted = if context.incoming > context.outgoing {
        "in"
    } else {
        "out"
    };
    // A purchase by card, also abroad with its rate of exchange, is no fee of the bank (#105).
    if chosen == FEES && !looks_like_fees(&context.name, &context.purposes) {
        return Ok(None);
    }
    Ok(categories
        .iter()
        .find(|(_, name, direction)| name == chosen && direction == wanted)
        .map(|(id, _, _)| *id))
}

fn trimmed(text: &str, at_most: usize) -> String {
    let text: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    text.chars().take(at_most).collect()
}

/// The rhythm of days between bookings, when they keep one.
fn rhythm(days: &[jiff::civil::Date]) -> Option<&'static str> {
    if days.len() < 3 {
        return None;
    }
    let mut gaps: Vec<i32> = days
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).get_days())
        .collect();
    gaps.sort_unstable();
    let middle = gaps[gaps.len() / 2];
    match middle {
        26..=35 => Some("monatlich"),
        85..=95 => Some("vierteljährlich"),
        355..=375 => Some("jährlich"),
        5..=9 => Some("wöchentlich"),
        _ => None,
    }
}

/// What the model learns of a party, from its bookings and documents.
pub fn context_of(conn: &Connection, party: i64) -> rusqlite::Result<Context> {
    let name: String =
        conn.query_row("SELECT name FROM parties WHERE id = ?1", [party], |row| {
            row.get(0)
        })?;
    let bookings: Vec<(String, i64, String, String)> = conn
        .prepare("SELECT day, amount_cents, kind, purpose FROM bookings WHERE party_id = ?1 AND replaced_by IS NULL ORDER BY day")?
        .query_map([party], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let outgoing = u32::try_from(bookings.iter().filter(|b| b.1 < 0).count()).unwrap_or(u32::MAX);
    let incoming = u32::try_from(bookings.iter().filter(|b| b.1 >= 0).count()).unwrap_or(u32::MAX);
    let mut amounts: std::collections::BTreeMap<i64, u32> = std::collections::BTreeMap::new();
    for booking in &bookings {
        *amounts.entry(booking.1).or_default() += 1;
    }
    let typical = amounts
        .iter()
        .max_by_key(|(cents, times)| (**times, -cents.abs()))
        .map(|(cents, times)| (Cents::new(*cents), *times));
    let days: Vec<jiff::civil::Date> = bookings.iter().filter_map(|b| b.0.parse().ok()).collect();
    let mut kinds: Vec<String> = Vec::new();
    let mut purposes: Vec<String> = Vec::new();
    for (_, _, kind, purpose) in bookings.iter().rev() {
        if !kinds.contains(kind) && kinds.len() < 3 {
            kinds.push(kind.clone());
        }
        let purpose = trimmed(purpose, 90);
        if !purpose.is_empty() && !purposes.contains(&purpose) && purposes.len() < 6 {
            purposes.push(purpose);
        }
    }
    let senders: Vec<String> = conn
        .prepare(
            "SELECT DISTINCT v.value FROM field_values v JOIN documents d ON d.id = v.document_id
             WHERE d.party_id = ?1 AND v.field IN ('sender', 'employer') LIMIT 3",
        )?
        .query_map([party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Context {
        party,
        name,
        outgoing,
        incoming,
        typical,
        rhythm: rhythm(&days),
        kinds,
        purposes,
        senders,
    })
}

/// The categories as the model gets them.
/// The categories by the name the rules and the model know them by: the key a category was seeded
/// with, which stays when the owner renames it (#147), else its name.
pub fn categories(conn: &Connection) -> rusqlite::Result<Vec<(i64, String, String)>> {
    conn.prepare("SELECT id, coalesce(rule_key, name), direction FROM categories ORDER BY direction, position, id")?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect()
}

/// The parties to ask: no category, never asked, with at least one booking.
pub fn waiting(conn: &Connection, limit: u32) -> rusqlite::Result<Vec<i64>> {
    conn.prepare(
        "SELECT p.id FROM parties p WHERE p.category_id IS NULL AND p.category_asked_at IS NULL AND p.category_by IS NULL
         AND EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL)
         ORDER BY (SELECT count(*) FROM bookings b WHERE b.party_id = p.id) DESC, p.id LIMIT ?1",
    )?
    .query_map([limit], |row| row.get(0))?
    .collect()
}

/// Keeps what the model chose, unless the owner chose meanwhile.
pub fn keep(
    conn: &Connection,
    party: i64,
    category: Option<i64>,
    now: Timestamp,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE parties SET category_id = coalesce(category_id, ?2),
            category_by = CASE WHEN category_id IS NULL AND ?2 IS NOT NULL THEN 'model' ELSE category_by END,
            category_asked_at = ?3
         WHERE id = ?1 AND (category_by IS NULL OR category_by <> 'owner')",
        params![party, category, now.to_string()],
    )?;
    Ok(())
}

fn with<T>(
    archive: &Mutex<Opened>,
    run: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> Option<T> {
    let guard = crate::archive::lock(archive);
    let Opened::Ready(ready) = &*guard else {
        return None;
    };
    run(ready.connection()).ok()
}

/// Asks the model for up to `limit` parties, the archive locked only to read and to keep.
/// Returns how many were asked, `None` when the model did not answer (they wait for the next pass).
pub fn pass(archive: &Mutex<Opened>, model: &dyn LocalModel, limit: u32) -> Option<usize> {
    let (categories, contexts) = with(archive, |conn| {
        let categories = categories(conn)?;
        let contexts = waiting(conn, limit)?
            .into_iter()
            .map(|party| {
                let context = context_of(conn, party)?;
                let rule = rule_of(
                    conn,
                    party,
                    &context.name,
                    context.incoming > context.outgoing,
                    &categories,
                )?;
                Ok((context, rule))
            })
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((categories, contexts))
    })?;
    for (context, rule) in &contexts {
        if payment_service(&context.name) {
            with(archive, |conn| {
                keep(conn, context.party, None, Timestamp::now())
            });
            continue;
        }
        if let Some(chosen) = *rule {
            with(archive, |conn| {
                keep(conn, context.party, chosen, Timestamp::now())
            });
            continue;
        }
        // Only an answer counts as one (#147): an error, also an unusable reply, is no "keine", the
        // party waits for the next pass.
        let Ok(chosen) = ask(model, context, &categories) else {
            return None;
        };
        with(archive, |conn| {
            keep(conn, context.party, chosen, Timestamp::now())
        });
    }
    Some(contexts.len())
}

/// Puts the rules above what the model gave before them (#100), once at each start: a party the
/// model categorized, or asked and answered none for (#111), and a rule knows takes the rule's
/// category, or none where it does not fit the direction. The owner's choice is never touched, and
/// a payment service loses the model's category (#116). Returns how many changed.
pub fn rules_over_model(conn: &Connection) -> rusqlite::Result<usize> {
    let categories = categories(conn)?;
    let parties: Vec<(i64, String, Option<i64>, i64, i64)> = conn
        .prepare(
            "SELECT p.id, p.name, p.category_id,
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents > 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents < 0)
             FROM parties p
             WHERE p.category_by = 'model' OR (p.category_by IS NULL AND p.category_asked_at IS NOT NULL)",
        )?
        .query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            ))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut changed = 0;
    let fees = categories
        .iter()
        .find(|(_, name, _)| name == FEES)
        .map(|(id, _, _)| *id);
    for (party, name, category, incoming, outgoing) in parties {
        // A payment service gets no category of its own, also one the model gave it before it was
        // known as one (#116); it stays asked.
        if payment_service(&name) {
            if category.is_some() {
                changed += conn.execute(
                    "UPDATE parties SET category_id = NULL, category_by = NULL WHERE id = ?1 AND category_by = 'model'",
                    [party],
                )?;
            }
            continue;
        }
        // The model's fee for a party that looks like no bank is asked again (#105).
        if category.is_some() && category == fees && name != crate::parties::BANK_FEE {
            let context = context_of(conn, party)?;
            if !looks_like_fees(&context.name, &context.purposes) {
                changed += conn.execute(
                    "UPDATE parties SET category_id = NULL, category_by = NULL, category_asked_at = NULL
                     WHERE id = ?1 AND category_by = 'model'",
                    [party],
                )?;
                continue;
            }
        }
        let Some(chosen) = rule_of(conn, party, &name, incoming > outgoing, &categories)? else {
            continue;
        };
        if chosen != category {
            changed += conn.execute(
                "UPDATE parties SET category_id = ?2, category_by = CASE WHEN ?2 IS NULL THEN NULL ELSE 'model' END
                 WHERE id = ?1 AND (category_by IS NULL OR category_by = 'model')",
                params![party, chosen],
            )?;
        }
    }
    Ok(changed)
}

/// The setting that marks the parties as asked once again with the question of #111.
const ASKED_AGAIN: &str = "categorize.asked_again";

/// Asks the model once again, with the better question of #111, for every party it answered none
/// for and no rule knows: its mark of being asked is taken, once per archive, so the next pass asks
/// it. Never a party the owner chose, a payment service or a party only of moves between own
/// accounts. Returns how many wait to be asked.
pub fn ask_again_once(conn: &Connection) -> rusqlite::Result<usize> {
    let done: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [ASKED_AGAIN],
            |row| row.get(0),
        )
        .optional()?;
    if done.is_some() {
        return Ok(0);
    }
    let categories = categories(conn)?;
    let parties: Vec<(i64, String, i64, i64)> = conn
        .prepare(
            "SELECT p.id, p.name,
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents > 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents < 0)
             FROM parties p
             WHERE p.category_by IS NULL AND p.category_id IS NULL AND p.category_asked_at IS NOT NULL
               AND EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL
                   AND NOT EXISTS (SELECT 1 FROM booking_pairs m
                       WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))",
        )?
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut again = 0;
    for (party, name, incoming, outgoing) in parties {
        if payment_service(&name)
            || rule_of(conn, party, &name, incoming > outgoing, &categories)?.is_some()
        {
            continue;
        }
        again += conn.execute(
            "UPDATE parties SET category_asked_at = NULL WHERE id = ?1 AND category_by IS NULL",
            [party],
        )?;
    }
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [ASKED_AGAIN],
    )?;
    Ok(again)
}

/// The setting that marks the parties in "Sonstige Ausgaben" as asked once again (#116). A new key
/// asks them once more: with "Einkäufe und Elektronik" in the list since #121.
const OTHER_ASKED_AGAIN: &str = "categorize.other_asked_again.121";

/// The category the model chose too often while it was not yet its last choice (#116).
const OTHER: &str = "Sonstige Ausgaben";

/// Asks the model once again, with the question of #116 that makes "Sonstige Ausgaben" its last
/// choice, for every party it put there and no rule knows: its category and its mark of being
/// asked are taken, once per archive, so the next pass asks it. Never a party the owner chose or a
/// party only of moves between own accounts. Returns how many wait to be asked.
pub fn ask_other_again_once(conn: &Connection) -> rusqlite::Result<usize> {
    let done: Option<String> = conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            [OTHER_ASKED_AGAIN],
            |row| row.get(0),
        )
        .optional()?;
    if done.is_some() {
        return Ok(0);
    }
    let categories = categories(conn)?;
    let parties: Vec<(i64, String, i64, i64)> = conn
        .prepare(
            "SELECT p.id, p.name,
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents > 0),
                (SELECT count(*) FROM bookings b WHERE b.party_id = p.id AND b.amount_cents < 0)
             FROM parties p JOIN categories c ON c.id = p.category_id
             WHERE p.category_by = 'model' AND coalesce(c.rule_key, c.name) = ?1
               AND EXISTS (SELECT 1 FROM bookings b WHERE b.party_id = p.id AND b.replaced_by IS NULL
                   AND NOT EXISTS (SELECT 1 FROM booking_pairs m
                       WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))",
        )?
        .query_map([OTHER], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut again = 0;
    for (party, name, incoming, outgoing) in parties {
        if rule_of(conn, party, &name, incoming > outgoing, &categories)?.is_some() {
            continue;
        }
        again += conn.execute(
            "UPDATE parties SET category_id = NULL, category_by = NULL, category_asked_at = NULL
             WHERE id = ?1 AND category_by = 'model'",
            [party],
        )?;
    }
    conn.execute(
        "INSERT INTO settings (key, value) VALUES (?1, '1') ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        [OTHER_ASKED_AGAIN],
    )?;
    Ok(again)
}

/// A pass a minute and a half after start, then every ten minutes, 40 parties at a time until
/// none waits.
pub fn start(archive: Arc<Mutex<Opened>>, model: Arc<dyn LocalModel>) {
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(90));
        loop {
            while let Some(asked) = pass(&archive, model.as_ref(), 40) {
                if asked == 0 {
                    break;
                }
            }
            std::thread::sleep(Duration::from_secs(600));
        }
    });
}

/// Whether a party's category was given by the model.
pub fn by_model(conn: &Connection, party: i64) -> rusqlite::Result<bool> {
    Ok(conn
        .query_row(
            "SELECT category_by FROM parties WHERE id = ?1",
            [party],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
        .as_deref()
        == Some("model"))
}

#[cfg(test)]
mod tests;
