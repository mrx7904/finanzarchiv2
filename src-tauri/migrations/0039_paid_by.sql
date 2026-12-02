-- An invoice another person paid for the owner (FA-97, #166). The row is the decision itself, as a link and a pair
-- are: the rule, what it saw, when, and whether it was undone. An undone one stays, so the archive asks no more. What
-- the owner transferred to that person for it are links with the rule `reimbursement`, each with its part in cents.
CREATE TABLE paid_by (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    document_id INTEGER NOT NULL REFERENCES documents (id),
    party_id INTEGER NOT NULL REFERENCES parties (id),
    rule TEXT NOT NULL CHECK (length(rule) > 0),
    inputs TEXT NOT NULL,
    decided_at TEXT NOT NULL,
    undone_at TEXT
) STRICT;

CREATE INDEX paid_by_document ON paid_by (document_id);
-- One payer at a time.
CREATE UNIQUE INDEX paid_by_live ON paid_by (document_id) WHERE undone_at IS NULL;
