-- What the way to an answer holds beyond its steps: how long the model took to load, the amounts it was asked to
-- write again and those code replaced, and what it thought after its last call. Empty for a question and for an
-- answer kept before.
ALTER TABLE chat_messages ADD COLUMN way TEXT NOT NULL DEFAULT '{}';
