-- What players write to be read once someone's dead (docs/adr/0186-wills-and-deafening.md): in which game, and the
-- words for each page. Only their writer reads them here. Once they're found they're a message in the chat.
ALTER TABLE room_people ADD COLUMN pages jsonb;
ALTER TABLE room_people ADD COLUMN pages_game integer;
ALTER TABLE room_people ADD COLUMN pages_at timestamptz;
ALTER TABLE room_people ADD CONSTRAINT pages_of_a_game
    CHECK ((pages IS NULL) = (pages_game IS NULL) AND (pages IS NULL) = (pages_at IS NULL));

-- With whom a will or a note was found, which of their deaths it was, and which it is.
ALTER TABLE room_messages ADD COLUMN found_with integer;
ALTER TABLE room_messages ADD COLUMN found_death integer;
ALTER TABLE room_messages ADD COLUMN found_page text CHECK (found_page IN ('will', 'note', 'forgery'));
ALTER TABLE room_messages ADD CONSTRAINT found_with_someone
    CHECK ((found_with IS NULL) = (found_death IS NULL) AND (found_with IS NULL) = (found_page IS NULL));

-- Going back over a death and through it again finds nothing twice.
CREATE UNIQUE INDEX room_messages_found
    ON room_messages (tenant, room, game, found_with, found_death, (found_page = 'note'))
    WHERE found_with IS NOT NULL;
