//! The bookings as "Umsätze" reads them from the archive: what a filter finds, page by page and by month, the detail
//! of one booking, and the words that name a booking or a document. The commands make the window's rows of these.

pub mod detail;
pub mod filter;
pub mod lines;
pub mod months;
pub mod page;

pub use filter::{Filter, PartyFilter};

/// Half of a move between own accounts that was not undone.
pub(crate) const MOVED: &str = "EXISTS (SELECT 1 FROM booking_pairs m WHERE (m.out_booking = b.id OR m.in_booking = b.id) AND m.undone_at IS NULL)";

/// The category that counts for a booking: its own, else that of its party, none where the owner said none.
pub(crate) const CATEGORY: &str =
    "iif(b.no_category, NULL, coalesce(b.category_id, p.category_id))";

/// The other booking of the pair `m` that the booking `?1` is half of.
const OTHER_HALF: &str = "CASE WHEN m.out_booking = ?1 THEN m.in_booking ELSE m.out_booking END";

#[cfg(test)]
mod tests;
