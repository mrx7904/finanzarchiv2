-- "Keine" for one booking (#149): the booking holds no category against its party's. Before, "Keine" wrote NULL, which
-- follows the party, so the party's category still showed and counted.
ALTER TABLE bookings ADD COLUMN no_category INTEGER NOT NULL DEFAULT 0 CHECK (no_category IN (0, 1));
