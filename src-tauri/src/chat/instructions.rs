//! What the model is told before the talk. Each sentence holds for any archive and any question, none is there for a
//! question of the measured set (knowledge/decision-chat.md, "What the model is told").

use jiff::civil::Date;

use crate::recurring::MONTHS;

const MONTHS_OF_A_QUARTER: i8 = 3;

/// How an answer is written, once the lookups returned.
const FORM: &str = "Dann antworte mit Text. Der erste Satz nennt den gefragten Wert und seinen Zeitraum. Nenne nichts, wonach nicht gefragt ist.
Schreibe Beträge genau so, wie sie im Ergebnis stehen, und rechne nicht selbst: für einen Unterschied, einen Anteil, eine Summe oder einen Mittelwert nimm vergleich oder rechnen.
Was du nicht gefunden hast, sagst du in einem Satz.
Mehrere Werte schreibst du als Liste mit „- “ oder als Tabelle mit „|“. Schreibe ohne Fettdruck, ohne Überschrift und ohne Angebot oder Frage am Schluss.";

/// The instructions of the chat on `today`.
pub(super) fn on(today: Date) -> String {
    format!("{}\n{FORM}", to_look_up(today))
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
Heute ist der {today}. Ohne Jahr ist {year} gemeint, letzter Monat ist {last_month} {last_months_year}, dieses Quartal ist {first} bis {last} {year}, letztes Jahr ist {year_before}.
Will die Frage eine Empfehlung, was der Besitzer mit seinem Geld tun soll, rufe sofort ablehnen auf und schlage nichts nach. Was im Archiv steht, ist kein Rat.
Sonst schlage zuerst mit den Werkzeugen nach. Findet ein Werkzeug nichts, versuche es einmal mit anderen Wörtern oder einem anderen Werkzeug.
Bei einer Anschlussfrage gelten Zeitraum und Thema der Frage davor, und was frühere Abfragen geliefert haben, darfst du wieder nennen. Schlage nur nach, was noch fehlt.",
        today = crate::days::german(today),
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
