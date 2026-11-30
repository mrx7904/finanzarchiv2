-- "Braucht keinen Beleg" (#63): a booking, or every booking of a party, the owner expects no document for, so it does
-- not count as a spending without one.
ALTER TABLE bookings ADD COLUMN needs_no_document INTEGER NOT NULL DEFAULT 0 CHECK (needs_no_document IN (0, 1));
ALTER TABLE parties ADD COLUMN needs_no_document INTEGER NOT NULL DEFAULT 0 CHECK (needs_no_document IN (0, 1));
