-- A message that claims a role (docs/adr/0089-claiming-a-role.md), by its identifier in the game's pack. It
-- can stand alone, so only a message without one needs words.
ALTER TABLE room_messages ADD COLUMN claim text;
ALTER TABLE room_messages DROP CONSTRAINT room_messages_words_check;
ALTER TABLE room_messages ADD CONSTRAINT room_messages_words_check
    CHECK (length(words) <= 500 AND (length(words) > 0 OR claim IS NOT NULL));
