//! What the model is told before the talk. Each sentence holds for any archive and any question, none is there for a
//! question of the measured set (knowledge/decision-chat.md, "What the model is told").

use jiff::civil::Date;

use crate::recurring::MONTHS;

const MONTHS_OF_A_QUARTER: i8 = 3;

/// The words of time the instructions reckon for the model: the day itself, and spans named by an adjective and a
/// noun. Any of the adjectives with any of the nouns names a span the model is told, as "diesen Monat" or "letztes
/// Jahr" does.
pub(super) const TODAY: &str = "Heute";
const LAST_MONTH: [&str; 2] = ["letzter", "Monat"];
const THIS_QUARTER: [&str; 2] = ["dieses", "Quartal"];
const LAST_YEAR: [&str; 2] = ["letztes", "Jahr"];
pub(super) const RECKONED_SPANS: [[&str; 2]; 3] = [LAST_MONTH, THIS_QUARTER, LAST_YEAR];

/// How an answer that names the value asked for is written, once the lookups returned.
const FORM_BRIEF: &str = "Dann antworte mit Text. Der erste Satz nennt den gefragten Wert und seinen Zeitraum. Nenne nichts, wonach nicht gefragt ist.
Schreibe Beträge genau so, wie sie im Ergebnis stehen, und rechne nicht selbst: für einen Unterschied, einen Anteil, eine Summe oder einen Mittelwert nimm vergleich oder rechnen.";

/// How an answer that places the value asked for is written, once the lookups returned: its first sentence is the one
/// of `FORM_BRIEF`, so the check of the amounts holds it as it holds a brief answer.
const FORM_DETAILED: &str = "Dann antworte mit Text. Der erste Satz nennt den gefragten Wert und seinen Zeitraum.
Danach ordne ihn in bis zu vier Sätzen oder einer kurzen Liste ein: im Vergleich zum Zeitraum davor oder zum Jahr davor, die größten Posten, was auffällt. Was dir dafür fehlt, schlägst du vorher nach.
Schreibe Beträge und Anteile genau so, wie sie im Ergebnis stehen, und rechne nicht selbst: für einen Unterschied, einen Anteil, eine Summe oder einen Mittelwert nimm vergleich oder rechnen.
Nenne keinen Grund für eine Änderung, den kein Ergebnis zeigt, gib keinen Rat und erkläre nicht die App.";

/// How every answer says what was not found and writes several values.
const FORM_OF_EVERY_DEPTH: &str = "Was du nicht gefunden hast, sagst du in einem Satz.
Mehrere Werte schreibst du als Liste mit „- “ oder als Tabelle mit „|“. Schreibe ohne Fettdruck, ohne Überschrift und ohne Angebot oder Frage am Schluss.";

/// The instructions of the chat on `today`, for an answer that names the value asked for.
pub(super) fn on(today: Date) -> String {
    format!("{}\n{FORM_BRIEF}\n{FORM_OF_EVERY_DEPTH}", to_look_up(today))
}

/// The instructions of the chat on `today`, for an answer that places the value asked for.
pub(super) fn detailed(today: Date) -> String {
    format!(
        "{}\n{FORM_DETAILED}\n{FORM_OF_EVERY_DEPTH}",
        to_look_up(today)
    )
}

/// The instructions without the form of an answer, for a model that wrote a text in place of looking up: a small one
/// takes the form for the task. The words of time are reckoned by code, so the model never reckons a date.
pub(super) fn to_look_up(today: Date) -> String {
    let year = today.year();
    let month = today.month();
    let (last_month, last_months_year) = if month == 1 {
        (12, year - 1)
    } else {
        (month - 1, year)
    };
    let first_of_quarter = (month - 1) / MONTHS_OF_A_QUARTER * MONTHS_OF_A_QUARTER + 1;
    format!(
        "Du beantwortest Fragen zum Finanzarchiv eines Privathaushalts auf Deutsch und sprichst den Besitzer mit du an.
{TODAY} ist der {today}. Ohne Jahr ist {year} gemeint, {last_month_words} ist {last_month} {last_months_year}, {quarter_words} ist {first} bis {last} {year}, {year_words} ist {year_before}.
Will die Frage eine Empfehlung, was der Besitzer mit seinem Geld tun soll, rufe sofort ablehnen auf und schlage nichts nach. Was im Archiv steht, ist kein Rat.
Sonst schlage zuerst mit den Werkzeugen nach. Findet ein Werkzeug nichts, versuche es einmal mit anderen Wörtern oder einem anderen Werkzeug.
Bei einer Anschlussfrage gelten Zeitraum und Thema der Frage davor, und was frühere Abfragen geliefert haben, darfst du wieder nennen. Schlage nur nach, was noch fehlt.",
        today = crate::days::german(today),
        last_month_words = LAST_MONTH.join(" "),
        quarter_words = THIS_QUARTER.join(" "),
        year_words = LAST_YEAR.join(" "),
        last_month = name_of(last_month),
        first = name_of(first_of_quarter),
        last = name_of(first_of_quarter + MONTHS_OF_A_QUARTER - 1),
        year_before = year - 1,
    )
}

/// The German name of a month from 1 to 12.
fn name_of(month: i8) -> &'static str {
    MONTHS[usize::from(month.unsigned_abs()).saturating_sub(1)]
}
