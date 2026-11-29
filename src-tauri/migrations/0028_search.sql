-- The search of Dokumente (#62): every line of every page in an FTS5 index of the bundled SQLite, umlauts folded
-- ("Müller" finds "Muller" and the reverse). The index holds no text of its own, it reads `page_lines`, and the
-- triggers keep it in step with every line written or deleted.
CREATE VIRTUAL TABLE page_lines_fts USING fts5(
    text,
    content = 'page_lines',
    content_rowid = 'rowid',
    tokenize = 'unicode61 remove_diacritics 2'
);
INSERT INTO page_lines_fts (page_lines_fts) VALUES ('rebuild');

CREATE TRIGGER page_lines_fts_insert AFTER INSERT ON page_lines BEGIN
    INSERT INTO page_lines_fts (rowid, text) VALUES (new.rowid, new.text);
END;
CREATE TRIGGER page_lines_fts_delete AFTER DELETE ON page_lines BEGIN
    INSERT INTO page_lines_fts (page_lines_fts, rowid, text) VALUES ('delete', old.rowid, old.text);
END;
CREATE TRIGGER page_lines_fts_update AFTER UPDATE ON page_lines BEGIN
    INSERT INTO page_lines_fts (page_lines_fts, rowid, text) VALUES ('delete', old.rowid, old.text);
    INSERT INTO page_lines_fts (rowid, text) VALUES (new.rowid, new.text);
END;
