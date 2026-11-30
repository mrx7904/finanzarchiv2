-- #80: the text of a booking as the quick search compares it (other side and purpose, folded by the core: lower case,
-- umlauts without their dots, ß as ss), kept once, so a search of 50,000 bookings needs no fold per row. Filled by
-- `search::quick::fill` for every booking that has none yet.
ALTER TABLE bookings ADD COLUMN search_text TEXT;
CREATE INDEX bookings_unfolded ON bookings (id) WHERE search_text IS NULL;
CREATE INDEX IF NOT EXISTS bookings_party ON bookings (party_id);
