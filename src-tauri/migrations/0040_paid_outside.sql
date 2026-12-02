-- An invoice paid from an account the archive has no statements of (FA-29, #167). The row is the decision itself, as
-- a link, a pair and a payer are: the rule, what it saw, when, and whether it was undone. It keeps the gross and the
-- day of the invoice, so the evaluations count the amount as spending of the owner although no booking carries it.
CREATE TABLE paid_outside (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    document_id INTEGER NOT NULL REFERENCES documents (id),
    cents INTEGER NOT NULL CHECK (cents > 0),
    day TEXT NOT NULL,
    rule TEXT NOT NULL CHECK (length(rule) > 0),
    inputs TEXT NOT NULL,
    decided_at TEXT NOT NULL,
    undone_at TEXT
) STRICT;

CREATE INDEX paid_outside_document ON paid_outside (document_id);
-- One decision at a time.
CREATE UNIQUE INDEX paid_outside_live ON paid_outside (document_id) WHERE undone_at IS NULL;
