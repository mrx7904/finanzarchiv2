-- The model that wrote an answer, and the chat's own model it answered in place of while the archive read with the
-- reader's model. Empty for a question and for an answer kept before.
ALTER TABLE chat_messages ADD COLUMN model TEXT NOT NULL DEFAULT '';
ALTER TABLE chat_messages ADD COLUMN in_place_of TEXT NOT NULL DEFAULT '';
