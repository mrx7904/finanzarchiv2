-- Kinds of accounts and the statements they expect (FA-93, #159). An account of cooperative shares or a depot gets no
-- monthly statement, so each account says its kind and what statements it expects: `statements` (as its statements
-- show, the median of before), `monthly`, `quarterly`, `yearly` or `none`. SQLite cannot change a CHECK, so `accounts`
-- is built anew by the pattern of 0012: the runner holds the foreign keys off and checks them before the commit, and
-- the new table takes the name the other tables refer to. An account kept by hand never expected a statement.
CREATE TABLE accounts_new (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    iban TEXT UNIQUE,
    bank TEXT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'giro' CHECK (kind IN ('giro', 'savings', 'card', 'shares', 'depot', 'cash', 'other')),
    opening_cents INTEGER,
    opening_day TEXT,
    opening_source TEXT CHECK (opening_source IN ('statement', 'owner')),
    created_at TEXT NOT NULL,
    by_hand INTEGER NOT NULL DEFAULT 0 CHECK (by_hand IN (0, 1)),
    expects TEXT NOT NULL DEFAULT 'statements' CHECK (expects IN ('statements', 'monthly', 'quarterly', 'yearly', 'none'))
) STRICT;

INSERT INTO accounts_new (id, iban, bank, name, kind, opening_cents, opening_day, opening_source, created_at, by_hand, expects)
SELECT id, iban, bank, name, kind, opening_cents, opening_day, opening_source, created_at, by_hand,
       CASE WHEN by_hand = 1 THEN 'none' ELSE 'statements' END
FROM accounts;

DROP TABLE accounts;

ALTER TABLE accounts_new RENAME TO accounts;
