-- #78: whether a file a watched folder held went to the intake, for the counts of "Ordner". A file of another kind, a
-- download left out and one that lay there when the downloads were switched on make no job.
ALTER TABLE seen_files ADD COLUMN taken INTEGER NOT NULL DEFAULT 1 CHECK (taken IN (0, 1));
UPDATE seen_files SET taken = 0 WHERE verdict IS NOT NULL AND verdict NOT LIKE 'Aus den Downloads übernommen%';
