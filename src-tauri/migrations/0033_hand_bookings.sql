-- Accounts without statements and their bookings by hand (#68). Such an account is made by the owner, has no IBAN, so
-- no statement can ever reach it (`statements::account_of` finds accounts by their IBAN), and only it takes bookings by
-- hand (`bookings.made_by = 'owner'`). A change or a removal of a booking by hand is a decision of the owner with
-- "Rückgängig": `before` holds the booking as it was (JSON); a removed booking counts no more by `replaced_by` itself.
ALTER TABLE accounts ADD COLUMN by_hand INTEGER NOT NULL DEFAULT 0 CHECK (by_hand IN (0, 1));

CREATE TABLE hand_changes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    booking_id INTEGER NOT NULL REFERENCES bookings (id),
    before TEXT NOT NULL,
    removed INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1)),
    decided_at TEXT NOT NULL,
    undone_at TEXT
) STRICT;

CREATE INDEX hand_changes_booking ON hand_changes (booking_id);
