//! The day from which the rules count an invoice as old.

use jiff::Timestamp;
use jiff::tz::{TimeZone, offset};

use super::find_in;
use super::test_rows::{booking, candidates_of, document, party, ready};
use crate::kinds::Kind;

/// Half past ten in the evening of UTC is half past midnight of the next day two hours east of it.
const LATE_EVENING_OF_UTC: &str = "2026-12-10T22:30:00Z";

#[test]
fn an_invoice_is_old_from_the_owners_day_and_not_from_the_day_of_utc() {
    let dir = tempfile::tempdir().unwrap();
    let ready = ready(dir.path());
    let conn = ready.connection();
    let shop = party(conn, "Muster Möbel");
    let settlement = booking(conn, "2026-11-28", -60_000, None, "MASTERCARD Abrechnung");
    // Without a means of payment it is old once its date lies more than `OLD_AFTER` days back, so on the 11th of
    // December and not yet on the 10th.
    let invoice = document(
        conn,
        1,
        Kind::Invoice,
        shop,
        &[("gross", "12000"), ("invoice_date", "2026-11-10")],
    );
    let now: Timestamp = LATE_EVENING_OF_UTC.parse().unwrap();

    find_in(conn, now, &TimeZone::UTC).unwrap();
    assert!(
        candidates_of(conn, invoice).is_empty(),
        "on the 10th of UTC it is not old yet"
    );
    find_in(conn, now, &TimeZone::fixed(offset(2))).unwrap();
    assert_eq!(
        candidates_of(conn, invoice),
        [settlement],
        "on the 11th of the owner's zone it is"
    );
}
