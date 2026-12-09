-- What the model thought on its way to an answer, kept with the answer so the way can be read later. Empty for a
-- question and for an answer kept before the model thought.
ALTER TABLE chat_messages ADD COLUMN thinking TEXT NOT NULL DEFAULT '';
