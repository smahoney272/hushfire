-- Whether a message is only for its readers, so the Narrator can't read it: one in a side room
-- (docs/adr/0091-side-rooms.md).
ALTER TABLE room_messages ADD COLUMN sealed boolean NOT NULL DEFAULT false;
ALTER TABLE room_messages ADD CONSTRAINT sealed_for_someone CHECK (NOT sealed OR readers IS NOT NULL);
