//! Who wrote an invoice: the seller, the firm at its head or the one its addresses name.

use super::super::parse::after_label;
use super::super::{Line, Value, could_be_a_name, head_line, mail_head, mail_sender, name};

/// Who sold names the sender of a marketplace invoice: the seller invoices, the marketplace only
/// sells on its behalf.
const SELLER: &[&str] = &["verkauft von", "sold by"];
/// Who the money goes to, in the bank details of an invoice: the firm that wrote it. Only a
/// name with a legal form, never the owner's.
const PAYEE: &[&str] = &["empfänger:", "zahlungsempfänger:", "kontoinhaber:"];

/// The close of a letter: the firm that signs stands in the next line.
const CLOSINGS: &[&str] = &["mit freundlichen grüßen", "freundliche grüße"];

/// Who declares the tax invoices, when no seller is named.
const INVOICER: &[&str] = &["umsatzsteuer erklärt durch"];

/// The name after a label at the start of a line, or in the next line when the label heads a block
/// of an address.
fn named_after<'a>(lines: &'a [Line], labels: &[&str]) -> Option<(&'a str, &'a Line)> {
    lines.iter().enumerate().find_map(|(index, line)| {
        let lower = line.text.trim().to_lowercase();
        let label = labels.iter().find(|label| lower.starts_with(*label))?;
        let rest = after_label(&line.text, label)?;
        if rest.is_empty() {
            let next = lines.get(index + 1).filter(|next| next.page == line.page)?;
            return could_be_a_name(&next.text).then(|| (next.text.trim(), next));
        }
        could_be_a_name(rest).then_some((rest, line))
    })
}

/// The head of the customer's column of an English invoice, as it ends a line.
const BILL_TO: &str = " bill to";
/// The words an invoice is titled with, never its sender.
const TITLES: &[&str] = &["rechnung", "invoice", "receipt", "factura"];

/// The seller of an English invoice that sets its name beside the customer's column: "Beispiel PBC
/// Bill to".
fn billed_by(lines: &[Line]) -> Option<(&str, &Line)> {
    lines.iter().find_map(|line| {
        let text = line.text.trim();
        let name = text
            .get(..text.len().checked_sub(BILL_TO.len())?)
            .filter(|_| text.to_lowercase().ends_with(BILL_TO))?
            .trim();
        could_be_a_name(name).then_some((name, line))
    })
}

/// The firm under the close of a letter, only with its legal form: a person may sign there too. A mail names its
/// sender itself, and its close may greet with "Ihre Beispiel AG".
fn signed_by(lines: &[Line]) -> Option<(&str, &Line)> {
    lines.windows(2).find_map(|pair| {
        let [close, signature] = pair else {
            return None;
        };
        let closes = CLOSINGS.contains(
            &close
                .text
                .trim()
                .trim_end_matches(',')
                .to_lowercase()
                .as_str(),
        );
        (closes && close.page == signature.page && name::has_legal_form(&signature.text))
            .then_some((signature.text.trim(), signature))
    })
}

/// The seller of "Verkauft von", else who declares the tax, else the first line of the first page
/// that is no label, no date and no amount: on a letter the name of the sender stands at the top.
/// The model reads it where this guess is wrong.
pub(super) fn sender(lines: &[Line], own: &[String]) -> Option<Value> {
    // A mail kept as its text names its sender in its "Von:" line, never in its head.
    let from = mail_sender(lines);
    let head = match &from {
        Some((name, line)) => Some((name.as_str(), *line)),
        None if mail_head(lines) > 0 => None,
        None => head_line(lines, TITLES, own).map(|line| (line.text.trim(), line)),
    };
    // A firm at the top is the sender; else the firm the money goes to, before a line that only
    // could be a name.
    let firm_at_head = head.filter(|(name, _)| name::has_legal_form(&name::clean(name)));
    let named = named_after(lines, SELLER)
        .or_else(|| named_after(lines, INVOICER))
        .or_else(|| billed_by(lines))
        .or(firm_at_head)
        .or_else(|| named_after(lines, PAYEE).filter(|(name, _)| name::has_legal_form(name)))
        .or_else(|| signed_by(lines).filter(|_| from.is_none()));
    if named.is_none()
        && from.is_none()
        && let Some(value) = firm_of_addresses(lines, head.map(|(name, _)| name), own)
    {
        return Some(value);
    }
    named
        .or(head)
        .map(|(shown, line)| Value::text_on("sender", name::clean(shown), line))
}

/// The sender of a document that names its firm only in its web and mail address: taken
/// when nothing names a firm and the line at the top is no name of it, never the owner.
fn firm_of_addresses(lines: &[Line], head: Option<&str>, own: &[String]) -> Option<Value> {
    let firm = name::firm_of_web(lines.iter().map(|line| line.text.as_str()))?;
    if head.is_some_and(|head| name::names_the_firm(head, &firm.name))
        || own
            .iter()
            .any(|name| name::names_the_firm(name, &firm.name))
    {
        return None;
    }
    let line = lines.get(firm.line)?;
    Some(Value::text_on("sender", firm.name, line))
}
