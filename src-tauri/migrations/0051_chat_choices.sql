-- A question back as the app or the model asked it: whether one choice or several may be taken (NULL for any other
-- message), what the owner sent to it (NULL until sent, then never again), the question back an owner's reply
-- answers, and the usual reading an answer took with the others it offers. The choices of before were written by the
-- model as plain texts: each becomes a choice of the model, and one of them could be taken.
ALTER TABLE chat_messages ADD COLUMN choosing TEXT CHECK (choosing IS NULL OR choosing IN ('one', 'several'));
ALTER TABLE chat_messages ADD COLUMN chosen TEXT CHECK (chosen IS NULL OR json_valid(chosen));
ALTER TABLE chat_messages ADD COLUMN reply_to INTEGER REFERENCES chat_messages (id);
ALTER TABLE chat_messages ADD COLUMN reading TEXT CHECK (reading IS NULL OR json_valid(reading));

UPDATE chat_messages
SET choices = (
        SELECT json_group_array(json_object('label', value, 'by', 'model'))
        FROM (SELECT value FROM json_each(chat_messages.choices) WHERE type = 'text' ORDER BY key)
    ),
    choosing = 'one'
WHERE json_valid(choices) AND json_array_length(choices) > 0;
