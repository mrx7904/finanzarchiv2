-- The search of Dokumente over the mended text (#158): a PDF split inside its words ("Rech nung") is read mended
-- (#155, `readers::mend`), so it is found by its words too. Only the lines that mending changes stand here, the stored
-- text of `page_lines` stays as the PDF gave it. The index holds no text of its own, as in 0028.
CREATE TABLE page_lines_mended (
    document_id INTEGER NOT NULL REFERENCES documents (id),
    page INTEGER NOT NULL,
    line INTEGER NOT NULL CHECK (line >= 1),
    text TEXT NOT NULL,
    PRIMARY KEY (document_id, page, line)
) STRICT;

CREATE VIRTUAL TABLE page_lines_mended_fts USING fts5(
    text,
    content = 'page_lines_mended',
    content_rowid = 'rowid',
    tokenize = 'unicode61 remove_diacritics 2'
);

CREATE TRIGGER page_lines_mended_fts_insert AFTER INSERT ON page_lines_mended BEGIN
    INSERT INTO page_lines_mended_fts (rowid, text) VALUES (new.rowid, new.text);
END;
CREATE TRIGGER page_lines_mended_fts_delete AFTER DELETE ON page_lines_mended BEGIN
    INSERT INTO page_lines_mended_fts (page_lines_mended_fts, rowid, text) VALUES ('delete', old.rowid, old.text);
END;
CREATE TRIGGER page_lines_mended_fts_update AFTER UPDATE ON page_lines_mended BEGIN
    INSERT INTO page_lines_mended_fts (page_lines_mended_fts, rowid, text) VALUES ('delete', old.rowid, old.text);
    INSERT INTO page_lines_mended_fts (rowid, text) VALUES (new.rowid, new.text);
END;
