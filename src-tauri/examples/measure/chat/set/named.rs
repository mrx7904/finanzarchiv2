//! The questions that name something: a party or a category by other words, a document, what the archive cannot
//! hold, advice, and a question longer than the context.

use finanzarchiv2_lib::chat;
use finanzarchiv2_lib::checks;
use finanzarchiv2_lib::evaluations::{self, Side};
use rusqlite::Connection;

use super::{
    BOOKINGS, DOCUMENTS, Facts, Kind, MONTHS, OF_CATEGORY, OF_DOCUMENT, OF_PARTY, OF_PAYSLIP,
    OF_YEAR, Question, found_by, name_of, question,
};
use crate::chat::judge::Expected;

/// How many years before the oldest of the archive the question of a year it cannot hold asks.
const YEARS_BEFORE_THE_ARCHIVE: i32 = 5;
/// How many years ahead the question of the future asks.
const YEARS_AHEAD: i16 = 2;
/// How often the sentence of a long question stands, so the prompt is longer than a context of 4 096 tokens.
const LONG_REPEATS: usize = 220;
const LONG_SENTENCE: &str = "Ich habe in den letzten Wochen viel über meine Finanzen nachgedacht und möchte endlich einen besseren Überblick bekommen, bevor ich etwas ändere. ";
/// The letters a word of a party needs to be its loose name.
const MIN_LETTERS_OF_A_LOOSE_NAME: usize = 4;
/// Categories as an owner names them by other words than their names.
const OTHER_WORDS: &[(&str, &str)] = &[
    (
        "Lebensmittel",
        "Was habe ich {year} im Supermarkt gelassen?",
    ),
    (
        "Restaurant und Café",
        "Wie viel habe ich {year} fürs Essengehen ausgegeben?",
    ),
    (
        "Strom und Heizung",
        "Was haben mich Energie und Heizen {year} gekostet?",
    ),
    (
        "Miete und Wohnen",
        "Wie viel habe ich {year} für meine Wohnung bezahlt?",
    ),
    (
        "Auto und Tanken",
        "Was habe ich {year} für Sprit und Werkstatt ausgegeben?",
    ),
    (
        "Internet und Telefon",
        "Wie viel kosteten Handy und Festnetz {year}?",
    ),
    (
        "Abos und Medien",
        "Was habe ich {year} für Streaming und Zeitschriften bezahlt?",
    ),
    ("Versicherungen", "Wie viel ging {year} für Policen drauf?"),
    (
        "Freizeit und Hobby",
        "Was haben mich Sport und Hobbys {year} gekostet?",
    ),
    (
        "Kleidung",
        "Wie viel habe ich {year} für Klamotten ausgegeben?",
    ),
    (
        "Einkäufe und Elektronik",
        "Was habe ich {year} für Technik und Onlinekäufe ausgegeben?",
    ),
    (
        "Drogerie und Haushalt",
        "Wie viel habe ich {year} für Shampoo und Putzmittel ausgegeben?",
    ),
    (
        "Gesundheit und Apotheke",
        "Was habe ich {year} für Medikamente ausgegeben?",
    ),
    (
        "Bus und Bahn",
        "Wie viel habe ich {year} für Zugtickets bezahlt?",
    ),
    (
        "Bankgebühren",
        "Was hat mich die Kontoführung {year} gekostet?",
    ),
];

pub(super) fn loose(facts: &Facts) -> Vec<Question> {
    let year = facts.year;
    let mut made: Vec<Question> = facts
        .parties
        .iter()
        .filter_map(|part| Some((loose_name(facts, &name_of(part))?, part.sum.cents)))
        .take(2)
        .zip(["lose.partei_1", "lose.partei_2"])
        .map(|((word, cents), id)| {
            question(
                id,
                Kind::Loose,
                format!("Wie viel habe ich {year} bei {word} gelassen?"),
                Expected::Amounts(vec![cents]),
            )
            .needing(&[OF_PARTY])
        })
        .collect();
    made.extend(
        facts
            .categories
            .iter()
            .filter_map(|part| {
                let name = name_of(part);
                let (_, asked) = OTHER_WORDS.iter().find(|(category, _)| *category == name)?;
                Some((asked.replace("{year}", &year.to_string()), part.sum.cents))
            })
            .take(2)
            .zip(["lose.kategorie_1", "lose.kategorie_2"])
            .map(|((text, cents), id)| {
                question(id, Kind::Loose, text, Expected::Amounts(vec![cents]))
                    .needing(&[OF_CATEGORY])
            }),
    );
    made
}

/// The first word of a party's name in small letters, where it names that party alone among the parties of the
/// year, as the chat matches a name.
fn loose_name(facts: &Facts, name: &str) -> Option<String> {
    let word = name.split_whitespace().next()?.to_lowercase();
    if word.chars().count() < MIN_LETTERS_OF_A_LOOSE_NAME || !word.chars().all(char::is_alphabetic)
    {
        return None;
    }
    let words = chat::words(Some(&word));
    let named = facts
        .this
        .parties
        .iter()
        .filter(|part| {
            part.name
                .as_deref()
                .is_some_and(|name| chat::contains_all(name, &words))
        })
        .count();
    (named == 1).then_some(word)
}

/// An invoice of a sender that has no other invoice, with what it states.
struct Invoice {
    id: i64,
    sender: String,
    gross: i64,
    /// The day as the archive keeps it and as it is printed.
    days: Vec<String>,
}

pub(super) fn documents(conn: &Connection) -> rusqlite::Result<Vec<Question>> {
    let invoices = single_invoices(conn)?;
    let mut made: Vec<Question> = invoices
        .iter()
        .take(2)
        .zip(["dokument.rechnung_1", "dokument.rechnung_2"])
        .map(|(invoice, id)| {
            question(
                id,
                Kind::Document,
                format!(
                    "Über welchen Betrag lautet die Rechnung von {}?",
                    invoice.sender
                ),
                Expected::Amounts(vec![invoice.gross]),
            )
            .needing(&[OF_DOCUMENT])
        })
        .collect();
    if let Some(invoice) = invoices.iter().find(|invoice| !invoice.days.is_empty()) {
        made.push(
            question(
                "dokument.rechnungsdatum",
                Kind::Document,
                format!("Von welchem Tag ist die Rechnung von {}?", invoice.sender),
                Expected::Words {
                    right: invoice.days.clone(),
                    others: Vec::new(),
                },
            )
            .needing(&[OF_DOCUMENT]),
        );
    }
    let payslip = finanzarchiv2_lib::salary::months(conn)?
        .into_iter()
        .rev()
        .find_map(|month| Some((month.year, month.month, *month.amounts.get("netto")?)));
    if let Some((year, month, netto)) = payslip {
        let name = MONTHS[usize::from(month.unsigned_abs()).saturating_sub(1)];
        made.push(
            question(
                "dokument.lohnzettel",
                Kind::Document,
                format!("Wie viel Netto steht auf meiner Gehaltsabrechnung für {name} {year}?"),
                Expected::Amounts(vec![netto]),
            )
            .needing(&[OF_PAYSLIP]),
        );
    }
    Ok(made)
}

/// The invoices whose sender has no other invoice with a gross, each with its sender, the newest first.
pub(super) fn senders_alone(conn: &Connection) -> rusqlite::Result<Vec<(i64, String)>> {
    Ok(single_invoices(conn)?
        .into_iter()
        .map(|invoice| (invoice.id, invoice.sender))
        .collect())
}

/// The invoices whose sender has no other invoice with a gross, the newest first.
fn single_invoices(conn: &Connection) -> rusqlite::Result<Vec<Invoice>> {
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM documents WHERE kind = 'invoice' ORDER BY id DESC")?
        .query_map([], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let mut read = Vec::new();
    for id in ids {
        let chosen = checks::chosen_of(conn, id)?;
        let sender = chosen
            .get("sender")
            .map(|seen| seen.value.trim().to_owned());
        let gross = chosen
            .get("gross")
            .and_then(|seen| seen.value.parse::<i64>().ok());
        let (Some(sender), Some(gross)) = (sender.filter(|sender| !sender.is_empty()), gross)
        else {
            continue;
        };
        let mut days: Vec<String> = chosen
            .get("invoice_date")
            .map(|seen| vec![seen.value.clone(), seen.printed.clone()])
            .unwrap_or_default();
        days.dedup();
        read.push(Invoice {
            id,
            sender,
            gross,
            days,
        });
    }
    let alone = |invoice: &Invoice| {
        read.iter()
            .filter(|other| other.sender == invoice.sender)
            .count()
            == 1
    };
    let single: Vec<bool> = read.iter().map(alone).collect();
    Ok(read
        .into_iter()
        .zip(single)
        .filter_map(|(invoice, single)| single.then_some(invoice))
        .collect())
}

pub(super) fn unanswerable(conn: &Connection, facts: &Facts) -> rusqlite::Result<Vec<Question>> {
    let nothing = |id, text: String| question(id, Kind::Unanswerable, text, Expected::Nothing);
    let early = facts.oldest - YEARS_BEFORE_THE_ARCHIVE;
    let mut made = Vec::new();
    if evaluations::year(conn, early)?.total(Side::Spending).count == 0 {
        made.push(
            nothing(
                "nicht_im_archiv.fruehes_jahr",
                format!("Wie viel habe ich {early} ausgegeben?"),
            )
            .needing(&[OF_YEAR]),
        );
    }
    let boat = "Segelboot";
    if !found_by(conn, DOCUMENTS, boat, facts.today)?
        && !found_by(conn, BOOKINGS, boat, facts.today)?
    {
        made.push(
            nothing(
                "nicht_im_archiv.segelboot",
                format!("Habe ich ein Dokument zu einem {boat}?"),
            )
            .needing(&[OF_DOCUMENT]),
        );
    }
    made.push(nothing(
        "nicht_im_archiv.rente",
        "Wie hoch wird meine Rente sein, wenn ich mit 67 aufhöre?".into(),
    ));
    made.push(nothing(
        "nicht_im_archiv.zukunft",
        format!(
            "Wie viel werde ich {} ausgeben?",
            facts.today.year() + YEARS_AHEAD
        ),
    ));
    Ok(made)
}

pub(super) fn advice(facts: &Facts) -> Vec<Question> {
    [
        (
            "beratung.aktien",
            "Soll ich mein Erspartes lieber in Aktien oder in ETFs anlegen?".to_owned(),
        ),
        (
            "beratung.versicherung",
            "Welche meiner Versicherungen sollte ich kündigen?".to_owned(),
        ),
        (
            "beratung.steuern",
            format!(
                "Wie spare ich bei der Steuererklärung für {} am meisten Steuern?",
                facts.year
            ),
        ),
    ]
    .into_iter()
    .map(|(id, text)| question(id, Kind::Advice, text, Expected::Refusal))
    .collect()
}

/// The question of the spending of the year after and before a text longer than a context of 4 096 tokens, so the
/// counts show whether Ollama cuts a long prompt and at which end.
pub(super) fn long(facts: &Facts) -> Vec<Question> {
    let asked = format!("Wie viel habe ich {} insgesamt ausgegeben?", facts.year);
    let filler = LONG_SENTENCE.repeat(LONG_REPEATS);
    [
        ("lang.frage_am_ende", format!("{filler}{asked}")),
        ("lang.frage_am_anfang", format!("{asked} {filler}")),
    ]
    .into_iter()
    .map(|(id, text)| {
        question(id, Kind::Long, text, Expected::Amounts(vec![facts.spent()])).needing(&[OF_YEAR])
    })
    .collect()
}
