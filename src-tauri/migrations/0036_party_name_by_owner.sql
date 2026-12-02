-- The name the owner gave a party (#148): the start no longer names it back by its spellings when the owner's name
-- folds like one of them.
ALTER TABLE parties ADD COLUMN name_by_owner INTEGER NOT NULL DEFAULT 0 CHECK (name_by_owner IN (0, 1));
