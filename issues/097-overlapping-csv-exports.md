# #97 Two CSV exports that overlap count each booking once

**Goal:** A bank's CSV exports of one account whose periods overlap give every booking of the shared days once, whichever is read first, and the bookings read before stop counting twice.
**Requirements**: FA-26 · **Depends on**: #21

Found on 2026-12-01 when the owner asked whether the import of the CSV files of the direct bank works: the four files of two accounts were taken in, read and add up, but two exports of each account overlap by three weeks, and the bookings of those weeks stood twice (14 on one account, 49 on the other). `join_twins` only joined a CSV with a PDF; two CSVs of one account were never held against each other. The old balance of the first export, which stood at zero, is right: the account was opened in that period.

## Done when

- [x] A CSV statement read beside another CSV statement of its account gives way pair by pair to the booking already there with the same day, amount, other side and purpose, so a day with two equal bookings keeps two (`statements::join_csv_twins`).
- [x] Reading an export again joins again and never doubles; removing the earlier export lets the later one's bookings count again.
- [x] The exports read before are joined once at each start (`statements::join_overlapping_csv`), the earlier export's bookings counting.
- [x] A test with two invented exports that overlap proves all three.

## Evidence

Built, 2026-12-01. `statements::tests::two_csv_exports_that_overlap_count_each_booking_once`. Compared on a read-only copy of the owner's archive before the change: every booking of the four files stands in the archive, none is missing, 63 stand twice. Counts of the checks in the commit.

## Out of scope

- A CSV of another bank's layout: #21 takes layout B only.
