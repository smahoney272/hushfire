-- The players the Narrator is talking to together, by seat and in order, for a message in a private talk
-- (docs/adr/0094-private-talks.md).
ALTER TABLE room_messages ADD COLUMN among integer[];
ALTER TABLE room_messages ADD CONSTRAINT talk_has_readers
    CHECK (among IS NULL OR (channel IS NULL AND readers IS NOT NULL));

-- A message in a game is in one of its channels, or in a talk. This was `(game IS NULL) = (channel IS NULL)`.
ALTER TABLE room_messages DROP CONSTRAINT room_messages_check;
ALTER TABLE room_messages ADD CONSTRAINT in_a_game_or_the_room
    CHECK ((game IS NULL) = (channel IS NULL AND among IS NULL));
