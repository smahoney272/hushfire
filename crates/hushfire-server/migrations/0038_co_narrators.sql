-- Several people can run one game (docs/adr/0068-co-narrators-and-handover.md).

-- Whether they help run the game. The one who leads it still has `narrator`, and a room has one at most.
ALTER TABLE room_people ADD COLUMN co_narrator boolean NOT NULL DEFAULT false;
ALTER TABLE room_people ADD CHECK (NOT (narrator AND co_narrator));

-- Who wrote a note, so that it goes with their account and in their download and nobody else's. The number
-- outlives the person's place in the room, so it isn't a reference.
ALTER TABLE room_texts ADD COLUMN written_by integer;

-- Whether a message's writer ran the game when they wrote it.
ALTER TABLE room_messages ADD COLUMN narrator boolean NOT NULL DEFAULT false;

-- Until now a room had one Narrator, who was always person 0. The owner of the tables is held to their policies
-- too, so those are off while it fills these in for every tenant.
ALTER TABLE room_people NO FORCE ROW LEVEL SECURITY;
ALTER TABLE room_texts NO FORCE ROW LEVEL SECURITY;
ALTER TABLE room_messages NO FORCE ROW LEVEL SECURITY;
UPDATE room_texts AS t SET written_by = p.person FROM room_people AS p
    WHERE p.tenant = t.tenant AND p.room = t.room AND p.narrator;
UPDATE room_messages SET narrator = true WHERE person = 0;
ALTER TABLE room_people FORCE ROW LEVEL SECURITY;
ALTER TABLE room_texts FORCE ROW LEVEL SECURITY;
ALTER TABLE room_messages FORCE ROW LEVEL SECURITY;
