-- Messages changed by whoever wrote them (docs/adr/0087-editing-messages.md): what each said before, the
-- first first. Only moderators see those, in a report, and whoever wrote it, in their own data.
ALTER TABLE room_messages ADD COLUMN earlier_words text[] NOT NULL DEFAULT '{}';
GRANT UPDATE (words, earlier_words) ON room_messages TO hushfire_server;

-- What was said can be evidence, so new words are only taken along with the ones they replace.
CREATE FUNCTION keep_earlier_words() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF NEW.earlier_words IS DISTINCT FROM array_append(OLD.earlier_words, OLD.words) THEN
        RAISE EXCEPTION 'a message''s earlier words have to be kept';
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER room_messages_keep_earlier_words
    BEFORE UPDATE OF words, earlier_words ON room_messages
    FOR EACH ROW EXECUTE FUNCTION keep_earlier_words();
