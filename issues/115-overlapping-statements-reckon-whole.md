# #115 A statement reckons with every booking printed on it

**Goal:** In Konten each statement adds up against the bank, also where another export counts some of its bookings in its place.
**Requirements**: FA-27 · **Depends on**: #97, #91

Seen by the owner on 2026-12-01: "bei ING weicht etwas ab, aber ich kann nichts dagegen tun. Was ist das Problem?" On a read-only copy of the archive: both accounts of the direct bank have two CSV exports that overlap; since #97 a booking of the shared days counts once, the twin in one export gives way to the other. The reckoning of each statement in Konten (`account_months::statements`) took only the bookings that count, so the statement whose twins gave way missed them: 994,44 € on the savings account, 81,57 € on the current account. Nothing the owner could do changed it.

## Done when

- [x] A statement reckons with every booking printed on it, also one another export or a CSV counts in its place; the account's balance and the evaluations still count each booking once.
- [x] The exports read before are joined newest first at start, so the export read earlier counts, as #97 decided.
- [x] A test of two overlapping exports: each statement adds up; it fails without the change.

## Evidence

Built, 2026-12-01. `statements::tests::two_csv_exports_that_overlap_count_each_booking_once`. On the copy of the owner's archive each of the four statements then adds up (−992,31 € of 18 bookings, 1.624,07 € of 266). Counts of the checks in the commit.

## Out of scope

- Which export's twin counts: the same either way for the balance; the earlier one since this issue.
