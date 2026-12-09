-- The deposits a depot proposes and the first value of a depot (FA-94, #206). "Nein" to a proposed deposit is kept, so
-- the booking is not proposed to that depot again. `booking_id` is no foreign key, so a booking that goes with its
-- statement never refuses anything (the lesson of #125).
CREATE TABLE depot_declined (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES accounts (id),
    booking_id INTEGER NOT NULL,
    decided_at TEXT NOT NULL,
    UNIQUE (account_id, booking_id)
) STRICT;

-- A depot starts with what it is worth, not with a "Startsaldo": the opening of a depot by hand is zero and what the
-- owner typed is its first value on the day of the opening. A depot made before kept the owner's amount as its
-- opening, which a deposit moved in after it would count a second time, so that amount becomes its first value. A
-- depot with a value or a booking on that day is left as it was: there the opening and the value would differ.
INSERT INTO depot_values (account_id, day, cents, source, entered_at)
SELECT a.id, a.opening_day, a.opening_cents, 'owner', a.created_at FROM accounts a
WHERE a.kind = 'depot' AND a.by_hand = 1 AND a.opening_source = 'owner' AND a.opening_day IS NOT NULL
  AND a.opening_cents <> 0
  AND NOT EXISTS (SELECT 1 FROM depot_values v WHERE v.account_id = a.id AND v.day = a.opening_day)
  AND NOT EXISTS (SELECT 1 FROM bookings b WHERE b.account_id = a.id AND b.day = a.opening_day);

UPDATE accounts SET opening_cents = 0
WHERE kind = 'depot' AND by_hand = 1 AND opening_source = 'owner' AND opening_cents <> 0
  AND EXISTS (SELECT 1 FROM depot_values v WHERE v.account_id = accounts.id AND v.day = accounts.opening_day
                AND v.cents = accounts.opening_cents AND v.entered_at = accounts.created_at)
  AND NOT EXISTS (SELECT 1 FROM bookings b WHERE b.account_id = accounts.id AND b.day = accounts.opening_day);
