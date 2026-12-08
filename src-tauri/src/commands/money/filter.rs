//! What "Umsätze" asks for, as the window sends it, and the filter of the core it is.

use serde::Deserialize;
use specta::Type;

use crate::bookings::{Filter, PartyFilter};
use crate::directions::BookingDirection;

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

impl BookingFilter {
    /// The bookings it leaves, whatever its page.
    pub(crate) fn core(&self) -> Filter {
        let ids = |ids: &Vec<u32>| ids.iter().copied().map(i64::from).collect();
        Filter {
            account: self.account.map(i64::from),
            from: self.from.clone(),
            to: self.to.clone(),
            category: self.category.map(i64::from),
            text: self.text.clone(),
            direction: self.direction,
            without_category: self.without_category,
            party: self.party.map(|party| match party {
                BookingParty::Of(id) => PartyFilter::Of(i64::from(id)),
                BookingParty::Without => PartyFilter::Without,
            }),
            bookings: self.bookings.as_ref().map(ids),
            document: self.document.clone(),
            except_categories: self.except_categories.as_ref().map(ids),
        }
    }
}
