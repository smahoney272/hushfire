-- A room whose games the rules run has a host instead of a Narrator
-- (docs/adr/0071-rooms-without-a-narrator.md). `room_people.narrator` marks the host there.
ALTER TABLE rooms ADD COLUMN by_rules boolean NOT NULL DEFAULT false;
