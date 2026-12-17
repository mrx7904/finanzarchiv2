-- The depth of an answer the owner chose for a chat: 'fitting' takes one per question, 'brief' names the value alone,
-- 'detailed' places it in a few sentences, 'thorough' does so after the model thought. Existing chats take 'fitting'.
ALTER TABLE chats ADD COLUMN depth TEXT NOT NULL DEFAULT 'fitting'
    CHECK (depth IN ('fitting', 'brief', 'detailed', 'thorough'));
