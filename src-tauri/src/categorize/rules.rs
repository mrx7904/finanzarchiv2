//! The rules before the model: a well-known name, a word of a trade or the purposes of a cash
//! machine give a party its category without a question.

use rusqlite::Connection;

use super::words::RULES;
use crate::parties::near::spelled_out;

/// The category a rule gives a name, when one does: `Some(None)` when the rule's category does not
/// fit the direction of the party's bookings (money saved that comes in on the savings account),
/// so neither the rule nor the model gives one.
pub fn by_rule(
    name: &str,
    incoming: bool,
    categories: &[(i64, String, String)],
) -> Option<Option<i64>> {
    // The settlements of a credit card sum purchases of every kind: no category, no question; the
    // fees of a bank are its fees.
    if name == crate::parties::CARD_SETTLEMENT {
        return Some(None);
    }
    if name == crate::parties::BANK_FEE {
        return in_direction(FEES, false, categories);
    }
    let name = spelled_out(name);
    let without_spaces = squeezed(&name);
    let (category, _) = RULES
        .iter()
        .flat_map(|(category, words)| words.iter().map(move |word| (*category, *word)))
        .filter(|(_, word)| names(&name, &without_spaces, word))
        .max_by_key(|(_, word)| word.len())?;
    in_direction(category, incoming, categories)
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

/// Whether most bookings of a party name a cash machine: a bank's own machine stands under
/// the bank's name, and only its purposes tell.
pub fn cash_machine(conn: &Connection, party: i64) -> rusqlite::Result<bool> {
    let texts: Vec<String> = conn
        .prepare(
            "SELECT kind || ' ' || purpose FROM bookings WHERE party_id = ?1 AND replaced_by IS NULL",
        )?
        .query_map([party], |row| row.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    let at_a_machine = texts
        .iter()
        .filter(|text| {
            let lower = text.to_lowercase();
            CASH_MACHINE.iter().any(|word| holds(&lower, word))
        })
        .count();
    Ok(at_a_machine * 2 > texts.len())
}

pub fn payment_service(name: &str) -> bool {
    let name = format!("{} ", name.to_lowercase());
    // At the start of a word, never inside one: "Kamollie" is no Mollie.
    PAYMENT_SERVICES.iter().any(|service| holds(&name, service))
}

/// The verdict of a rule for a category in a direction: `Some(None)` when it does not fit the
/// direction, `None` (no verdict) when the owner removed it, so the model is asked instead.
pub(super) fn in_direction(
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

/// Whether a name with its umlauts written out holds a word of a rule: at the start of one of its words, or, for a long
/// word without an end of its own, anywhere in the name without spaces, as a statement prints a
/// name with a space torn into a word ("Beispiel Filmp alast") or a trade joined to the name
/// ("Beispielapotheke").
fn names(name: &str, name_without_spaces: &str, word: &str) -> bool {
    let word = spelled_out(word);
    if ALSO_NAMES.contains(&word.as_str()) {
        return whole(name, &word);
    }
    holds(name, &word)
        || (!word.ends_with(' ')
            && word.chars().count() >= MIN_LETTERS_INSIDE_A_NAME
            && name_without_spaces.contains(&squeezed(&word)))
}

/// Whether a lowered text holds a word at the start of one of its words. A word ending in a space
/// ends there, and the end of the text counts as a space.
fn holds(lower: &str, word: &str) -> bool {
    crate::readers::parse::has_label(&format!("{lower} "), word)
}

/// Whether a lowered text holds a word as a whole word: no letter or digit before or after it.
fn whole(lower: &str, word: &str) -> bool {
    lower.match_indices(word).any(|(at, found)| {
        let before = lower[..at].chars().next_back();
        let after = lower[at + found.len()..].chars().next();
        before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric())
    })
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect()
}

/// Words of the rules that are also names of persons: they count only as a whole word, so
/// "Aldinger" is no Aldi and "Wolters" no Wolt, while "ALDI-SUED" still is.
const ALSO_NAMES: &[&str] = &[
    "aldi", "norma", "wolt", "shell", "zara", "cafe", "café", "toom", "esso", "avia", "takko",
    "denns", "hussel", "tegut", "famila", "globus",
];

/// A word of a rule this long is also found inside a name whose spaces are taken out: it names
/// its trade inside another word.
const MIN_LETTERS_INSIDE_A_NAME: usize = 7;

const CASH: &str = "Bargeld";

/// The words of a booking that name a cash machine: "GAA <place>/…" of a bank's own
/// machine, "Bargeldauszahlung", "Auszahlung GA".
const CASH_MACHINE: &[&str] = &[
    "gaa ",
    "geldautomat",
    "bargeld",
    "barauszahlung",
    "bareinzahlung",
    "auszahlung ga ",
];

/// The model gives it to a party only where the party looks like a bank or its bookings like fees.
pub(super) const FEES: &str = "Bankgebühren";

/// Whether a party looks like a bank or its bookings like fees, so "Bankgebühren" may fit.
pub(super) fn looks_like_fees(name: &str, purposes: &[String]) -> bool {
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
/// own shop and is that shop. The processors of card payments at a till are services too:
/// a bank prints "DZ BANK AG", "PAYONE GmbH" or only "Lastschrift aus Kartenzahlung" as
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
