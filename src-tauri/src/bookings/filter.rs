//! What "Umsätze" asks for and the bookings that answer it: the tables, the condition and its twelve values, so a
//! page, the heads of its months and its days count the same bookings.

use rusqlite::types::Value;

use crate::directions::BookingDirection;
use crate::money::Cents;

/// The party whose bookings the filter leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartyFilter {
    Of(i64),
    /// The bookings no party was found for.
    Without,
}

/// A part that is `None` leaves every booking.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub account: Option<i64>,
    /// ISO days, both included.
    pub from: Option<String>,
    pub to: Option<String>,
    pub category: Option<i64>,
    /// Found in the other side, the purpose or the party, and as an amount in or out where it reads as one.
    pub text: Option<String>,
    pub direction: Option<BookingDirection>,
    /// Only the bookings without a category, their own or their party's.
    pub without_category: Option<bool>,
    pub party: Option<PartyFilter>,
    pub bookings: Option<Vec<i64>>,
    /// "with" a linked document, or "without" one: a spending that is no move and that the owner did not mark as
    /// needing none, itself or by its party.
    pub document: Option<String>,
    /// The spending of every category but these, and of none.
    pub except_categories: Option<Vec<i64>>,
}

pub(crate) const JOINED: &str = "FROM bookings b LEFT JOIN parties p ON p.id = b.party_id LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))";
pub(crate) const CONDITION: &str = "b.replaced_by IS NULL
             AND (?1 IS NULL OR b.account_id = ?1)
             AND (?2 IS NULL OR b.day >= ?2) AND (?3 IS NULL OR b.day <= ?3)
             AND (?4 IS NULL OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) = ?4)
             AND (?5 IS NULL OR b.other_side LIKE ?5 OR b.purpose LIKE ?5 OR p.name LIKE ?5 OR abs(b.amount_cents) = ?8)
             AND (?6 IS NULL
                  OR (?6 = 'moves' AND EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL))
                  OR (?6 IN ('in', 'out')
                      AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
                      AND (CASE WHEN b.amount_cents >= 0 THEN coalesce(c.direction, '') <> 'out' ELSE coalesce(c.direction, '') = 'in' END) = (?6 = 'in')))
             AND (coalesce(?7, 0) = 0 OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) IS NULL)
             AND (?9 IS NULL
                  OR (?9 = 'with' AND EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL))
                  OR (?9 = 'without' AND b.amount_cents < 0
                      AND NOT EXISTS (SELECT 1 FROM links l WHERE l.booking_id = b.id AND l.undone_at IS NULL)
                      AND NOT EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)
                      AND b.needs_no_document = 0 AND coalesce(p.needs_no_document, 0) = 0))
             AND (?10 IS NULL OR (?10 = 'without' AND b.party_id IS NULL) OR b.party_id = ?10)
             AND (?11 IS NULL OR b.id IN (SELECT value FROM json_each(?11)))
             AND (?12 IS NULL OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) IS NULL
                  OR iif(b.no_category, NULL, coalesce(b.category_id, p.category_id)) NOT IN (SELECT value FROM json_each(?12)))";

/// The values of `CONDITION`, `?1` to `?12`.
pub(crate) fn values(filter: &Filter) -> Vec<Value> {
    let only = filter.bookings.as_ref().map(|ids| in_json(ids));
    let except = filter.except_categories.as_ref().map(|ids| in_json(ids));
    let int = |value: Option<i64>| value.map_or(Value::Null, Value::Integer);
    let text = |value: Option<String>| value.map_or(Value::Null, Value::Text);
    vec![
        int(filter.account),
        text(filter.from.clone()),
        text(filter.to.clone()),
        int(filter.category),
        text(pattern(filter.text.as_deref())),
        text(
            filter
                .direction
                .map(|direction| direction.code().to_owned()),
        ),
        int(filter.without_category.map(i64::from)),
        int(amount(filter.text.as_deref())),
        text(filter.document.clone()),
        party_value(filter.party),
        text(only),
        text(except),
    ]
}

/// `values` and after them the values of a query's own conditions, from `?13` on.
pub(crate) fn values_and(filter: &Filter, more: impl IntoIterator<Item = Value>) -> Vec<Value> {
    values(filter).into_iter().chain(more).collect()
}

/// The pattern a typed text is found by, none for a text that is empty.
fn pattern(typed: Option<&str>) -> Option<String> {
    typed
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| format!("%{}%", text.replace('%', "")))
}

/// An amount typed into the search finds the bookings of that amount, in or out. A text that is none finds by its
/// letters alone.
fn amount(typed: Option<&str>) -> Option<i64> {
    typed
        .map(str::trim)
        .and_then(|text| Cents::parse_de(text.trim_end_matches('€').trim()).ok())
        .map(|cents| cents.value().abs())
}

/// The id of a party, or the word the condition reads for the bookings without one.
fn party_value(party: Option<PartyFilter>) -> Value {
    match party {
        Some(PartyFilter::Of(id)) => Value::Integer(id),
        Some(PartyFilter::Without) => Value::Text("without".to_owned()),
        None => Value::Null,
    }
}

fn in_json(ids: &[i64]) -> String {
    // A list of numbers is always written.
    serde_json::to_string(ids).unwrap_or_else(|_| "[]".into())
}
