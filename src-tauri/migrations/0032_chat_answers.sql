-- The chat in four steps (#90): an answer keeps what proves it, a chat its pin and its range.
-- `steps` the lookups as they ran (their name in words, what was asked, what was found, the time),
-- `proofs` each amount of the answer with the lookup that returned it and that lookup's sources,
-- `checked` how many amounts were checked, `asked` the lookups over bookings, from which an
-- "Aufstellung" is made anew when it is opened. Older answers keep empty lists.
ALTER TABLE chat_messages ADD COLUMN steps TEXT NOT NULL DEFAULT '[]';
ALTER TABLE chat_messages ADD COLUMN proofs TEXT NOT NULL DEFAULT '[]';
ALTER TABLE chat_messages ADD COLUMN checked INTEGER NOT NULL DEFAULT 0;
ALTER TABLE chat_messages ADD COLUMN asked TEXT NOT NULL DEFAULT '[]';
ALTER TABLE chats ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
-- The range of the field: NULL for the whole archive, else a year.
ALTER TABLE chats ADD COLUMN range_year INTEGER;
