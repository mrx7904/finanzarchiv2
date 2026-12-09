-- Every document of a sender for the taxes, within a period (FA-107, #207). A rule holds the party, the assignment
-- it gives and the period by the date of a document, each end optional. What is refunded is a share of each document
-- (`refunded_parts` of `refunded_whole`), reckoned to cents when the rule assigns. With `with_bookings` it also takes
-- the bookings to the party without a linked document.
CREATE TABLE tax_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    party_id INTEGER NOT NULL REFERENCES parties (id),
    category TEXT NOT NULL CHECK (length(category) > 0),
    share_percent INTEGER NOT NULL DEFAULT 100 CHECK (share_percent BETWEEN 1 AND 100),
    refunded_parts INTEGER NOT NULL DEFAULT 0 CHECK (refunded_parts >= 0),
    refunded_whole INTEGER NOT NULL DEFAULT 1 CHECK (refunded_whole > 0 AND refunded_parts <= refunded_whole),
    from_day TEXT,
    until_day TEXT,
    with_bookings INTEGER NOT NULL DEFAULT 0 CHECK (with_bookings IN (0, 1)),
    made_at TEXT NOT NULL,
    CHECK (from_day IS NULL OR until_day IS NULL OR from_day <= until_day)
) STRICT;
CREATE INDEX tax_rules_party ON tax_rules (party_id);

-- The rule that made an assignment. The owner's own assignment, or one the owner changed since, has none.
ALTER TABLE tax_assignments ADD COLUMN rule_id INTEGER REFERENCES tax_rules (id);

-- An entry of a rule the owner took back ("Rückgängig", "Keine Steuer"): the rule never assigns it again. The ids are no
-- foreign keys, so a document or a booking that goes never refuses anything (the lesson of #125).
CREATE TABLE tax_rule_declined (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    rule_id INTEGER NOT NULL REFERENCES tax_rules (id),
    document_id INTEGER,
    booking_id INTEGER,
    declined_at TEXT NOT NULL,
    CHECK ((document_id IS NULL) <> (booking_id IS NULL))
) STRICT;
CREATE UNIQUE INDEX tax_rule_declined_document ON tax_rule_declined (rule_id, document_id) WHERE document_id IS NOT NULL;
CREATE UNIQUE INDEX tax_rule_declined_booking ON tax_rule_declined (rule_id, booking_id) WHERE booking_id IS NOT NULL;
