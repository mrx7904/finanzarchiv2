-- What the lookups of an answer returned, so a follow-up sees what the talk found, and the choices of an answer
-- that asks back. Empty lists for a question and for an answer kept before.
ALTER TABLE chat_messages ADD COLUMN looked_up TEXT NOT NULL DEFAULT '[]';
ALTER TABLE chat_messages ADD COLUMN choices TEXT NOT NULL DEFAULT '[]';
