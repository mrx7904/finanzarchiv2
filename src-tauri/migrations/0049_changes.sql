-- One log of every change to the archive (FA-112, #215): what it touched, before and after, when and who made it.
-- The rows are captured by temporary triggers the app builds from the schema at every open (changes::watch),
-- so no later migration has to keep them in step.
CREATE TABLE changes (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    action TEXT NOT NULL CHECK (length(action) > 0),       -- changes::Action::code(), a closed set in Rust
    actor TEXT NOT NULL CHECK (actor IN ('window', 'rule', 'chat')),
    rule TEXT,                                             -- the rule's code when actor = 'rule'
    sentence TEXT,                                         -- the owner's sentence when actor = 'chat'
    chat_message INTEGER REFERENCES chat_messages (id) ON DELETE SET NULL, -- the entry stays when its chat goes
    summary TEXT,                                          -- a German line of what changed, written by the code
    made_at TEXT NOT NULL,
    undoes INTEGER REFERENCES changes (id),                -- a way back is a change of its own
    undone_by INTEGER REFERENCES changes (id),
    CHECK ((actor = 'rule') = (rule IS NOT NULL)),
    CHECK ((actor = 'chat') = (sentence IS NOT NULL AND length(sentence) > 0))
) STRICT;
CREATE INDEX changes_actor ON changes (actor, id);

CREATE TABLE change_rows (
    id INTEGER PRIMARY KEY AUTOINCREMENT,                  -- the order of writing; a way back runs it backwards
    change_id INTEGER NOT NULL REFERENCES changes (id),
    table_name TEXT NOT NULL,
    row_key TEXT NOT NULL CHECK (json_valid(row_key)),     -- the values of the primary key, a JSON array
    before TEXT CHECK (before IS NULL OR json_valid(before)),
    after TEXT CHECK (after IS NULL OR json_valid(after)),
    CHECK (before IS NOT NULL OR after IS NOT NULL)
) STRICT;
CREATE INDEX change_rows_change ON change_rows (change_id);
CREATE INDEX change_rows_row ON change_rows (table_name, row_key);

-- What a change is about, for "Warum?". No foreign key: a deleted document is never refused for its log.
CREATE TABLE change_subjects (
    change_id INTEGER NOT NULL REFERENCES changes (id),
    kind TEXT NOT NULL CHECK (kind IN ('booking', 'document', 'party')),
    subject INTEGER NOT NULL,
    PRIMARY KEY (change_id, kind, subject)
) STRICT;
CREATE INDEX change_subjects_subject ON change_subjects (kind, subject, change_id);
