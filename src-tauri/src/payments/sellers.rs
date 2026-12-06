//! How a receipt and an invoice name one seller, and how a number is looked for in a text.

use rusqlite::Connection;

use super::{MIN_CONTAINED_NAME, MIN_NUMBER_IN_TEXT, value_of};

pub(crate) fn names_match(payee: &str, sender: &str) -> bool {
    let (payee, sender) = (crate::parties::fold(payee), crate::parties::fold(sender));
    if payee.is_empty() || sender.is_empty() {
        return false;
    }
    let (short, long) = if payee.len() <= sender.len() {
        (&payee, &sender)
    } else {
        (&sender, &payee)
    };
    short == long || (short.chars().count() >= MIN_CONTAINED_NAME && long.contains(short.as_str()))
}

/// A document with the name it gives the seller.
pub(super) struct Named<'a> {
    pub document: i64,
    pub name: &'a str,
}

/// Whether a receipt names the payment company of an invoice's seller: both names begin with the same word, or a
/// number of the one stands in the text of the other (the order or the invoice number of the invoice in the
/// receipt, the order number of the receipt in the invoice).
pub(super) fn same_seller(
    conn: &Connection,
    receipt: &Named,
    invoice: &Named,
) -> rusqlite::Result<bool> {
    if first_word(receipt.name)
        .is_some_and(|word| first_word(invoice.name).as_deref() == Some(word.as_str()))
    {
        return Ok(true);
    }
    let of_invoice: Vec<String> = [
        number_for_a_text(value_of(conn, invoice.document, "order_number")?),
        number_for_a_text(value_of(conn, invoice.document, "invoice_number")?),
    ]
    .into_iter()
    .flatten()
    .collect();
    if !of_invoice.is_empty() {
        let text = folded_text(conn, receipt.document)?;
        if of_invoice
            .iter()
            .any(|number| text.contains(number.as_str()))
        {
            return Ok(true);
        }
    }
    Ok(
        match number_for_a_text(value_of(conn, receipt.document, "order_number")?) {
            Some(order) => folded_text(conn, invoice.document)?.contains(order.as_str()),
            None => false,
        },
    )
}

/// A number folded, when it is long enough to be looked for in a text.
fn number_for_a_text(number: Option<String>) -> Option<String> {
    number
        .map(|number| folded(&number))
        .filter(|number| number.len() >= MIN_NUMBER_IN_TEXT)
}

/// The first word of a name, when it can tell a seller: no legal form, long enough, no word every payment company
/// carries.
fn first_word(name: &str) -> Option<String> {
    let lowered = crate::naming::without_legal_form(name).to_lowercase();
    lowered
        .split(|c: char| !c.is_alphanumeric())
        .find(|word| !word.is_empty())
        .filter(|word| {
            word.chars().count() >= crate::links::parameters::MIN_WORD
                && !crate::links::parameters::COMMON_WORDS.contains(word)
        })
        .map(str::to_owned)
}

/// A number as it is compared with a text: its letters and digits, lowered.
pub(super) fn folded(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

pub(super) fn folded_text(conn: &Connection, document: i64) -> rusqlite::Result<String> {
    Ok(folded(
        &crate::documents::lines_of(conn, document)?.join(" "),
    ))
}
