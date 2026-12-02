-- The rules know a category by a key that stays when the owner renames it (#147). Every category there is gets its name
-- as its key; one the owner adds later has none, so no rule gives it.
ALTER TABLE categories ADD COLUMN rule_key TEXT;
UPDATE categories SET rule_key = name;
