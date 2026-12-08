//! What "Umsätze" asks for and the bookings that answers: the tables, the condition and its twelve values, so a page,
//! the heads of its months and its days count the same bookings.

use serde::Deserialize;
use specta::Type;

use crate::directions::BookingDirection;
use crate::money::Cents;

/// The party whose bookings the filter leaves.
#[derive(Debug, Clone, Copy, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum BookingParty {
    Of(u32),
    /// The bookings no party was found for.
    Without,
}

impl BookingParty {
    /// The id of the party, none for the bookings without one.
    pub fn id(self) -> Option<u32> {
        match self {
            Self::Of(id) => Some(id),
            Self::Without => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BookingFilter {
    pub account: Option<u32>,
    /// ISO days, both included.
    pub from: Option<String>,
    pub to: Option<String>,
    pub category: Option<u32>,
    pub text: Option<String>,
    pub offset: u32,
    pub limit: u32,
    /// A booking a jump leads to: the page starts a little before it, wherever it stands, and `offset` is ignored.
    pub around: Option<u32>,
    pub direction: Option<BookingDirection>,
    /// Only the bookings without a category, their own or their party's.
    pub without_category: Option<bool>,
    /// The bookings of one party, or of none, as a figure of "Auswertungen" sums them.
    pub party: Option<BookingParty>,
    pub bookings: Option<Vec<u32>>,
    /// "with" a linked document, or "without" one: a spending that is no move and that the owner did not mark as
    /// needing none, itself or by its party.
    pub document: Option<String>,
    /// The spending of every category but these, and of none, as the group "Übrige" of a chart of "Auswertungen" sums
    /// it.
    pub except_categories: Option<Vec<u32>>,
}

pub(crate) const FILTER_JOINED: &str = "FROM bookings b LEFT JOIN parties p ON p.id = b.party_id LEFT JOIN categories c ON c.id = iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))";
pub(crate) const FILTER_CONDITION: &str = "b.replaced_by IS NULL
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

/// The values of `FILTER_CONDITION`, `?1` to `?12`.
pub(crate) fn filter_values(filter: &BookingFilter) -> Vec<rusqlite::types::Value> {
    use rusqlite::types::Value;
    let text = filter
        .text
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(|text| format!("%{}%", text.replace('%', "")));
    // An amount typed into the search finds the bookings of that amount, in or out. A text that is none finds by its
    // letters alone.
    let amount = filter
        .text
        .as_deref()
        .map(str::trim)
        .and_then(|text| Cents::parse_de(text.trim_end_matches('€').trim()).ok())
        .map(|cents| cents.value().abs());
    let only = filter.bookings.as_ref().map(|ids| in_json(ids));
    let except = filter.except_categories.as_ref().map(|ids| in_json(ids));
    let int = |value: Option<i64>| value.map_or(Value::Null, Value::Integer);
    let text_value = |value: Option<String>| value.map_or(Value::Null, Value::Text);
    vec![
        int(filter.account.map(i64::from)),
        text_value(filter.from.clone()),
        text_value(filter.to.clone()),
        int(filter.category.map(i64::from)),
        text_value(text),
        text_value(
            filter
                .direction
                .map(|direction| direction.code().to_owned()),
        ),
        int(filter.without_category.map(i64::from)),
        int(amount),
        text_value(filter.document.clone()),
        party_value(filter.party),
        text_value(only),
        text_value(except),
    ]
}

/// The id of a party, or the word the condition reads for the bookings without one.
fn party_value(party: Option<BookingParty>) -> rusqlite::types::Value {
    use rusqlite::types::Value;
    match party {
        Some(BookingParty::Of(id)) => Value::Integer(i64::from(id)),
        Some(BookingParty::Without) => Value::Text("without".to_owned()),
        None => Value::Null,
    }
}

fn in_json(ids: &[u32]) -> String {
    // A list of numbers is always written.
    serde_json::to_string(ids).unwrap_or_else(|_| "[]".into())
}
