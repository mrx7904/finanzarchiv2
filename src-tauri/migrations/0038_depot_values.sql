-- A depot kept by hand (FA-94, #160). The owner enters what the depot is worth on a day, as often as they like: whole
-- cents, the day, and the owner as the only source, so no reader ever writes or overwrites a value. The balance of the
-- depot on a day is the last value up to it plus the bookings after the value's day (`accounts::balance_on`). The
-- deposits stay the bookings of the account, apart from the values.
CREATE TABLE depot_values (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES accounts (id),
    day TEXT NOT NULL,
    cents INTEGER NOT NULL,
    source TEXT NOT NULL DEFAULT 'owner' CHECK (source = 'owner'),
    entered_at TEXT NOT NULL,
    UNIQUE (account_id, day)
) STRICT;

-- "Künftig immer" of "Umbuchung nach …": bookings out to the same payee from `since_day` on are moved into the account
-- by themselves, the payee known by its IBAN, else by its party. `pair_id` is the owner's move the rule came from; it
-- is no foreign key, so a pair that goes with its statement never refuses anything (the lesson of #125).
CREATE TABLE move_rules (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    account_id INTEGER NOT NULL REFERENCES accounts (id),
    iban TEXT,
    party_id INTEGER REFERENCES parties (id),
    since_day TEXT NOT NULL,
    pair_id INTEGER,
    created_at TEXT NOT NULL,
    ended_at TEXT,
    CHECK (iban IS NOT NULL OR party_id IS NOT NULL)
) STRICT;

CREATE INDEX move_rules_account ON move_rules (account_id);
