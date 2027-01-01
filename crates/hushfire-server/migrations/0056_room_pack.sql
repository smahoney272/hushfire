-- Which version of its game's pack a room plays, unless that comes with the app (docs/adr/0011-pack-versioning.md). It follows
-- updates that leave the game as it was, and its Narrator chooses about the others. The pack can be taken down while the
-- room is open, so nothing holds it here.
ALTER TABLE rooms ADD COLUMN pack text;
CREATE INDEX rooms_pack ON rooms (tenant, pack) WHERE pack IS NOT NULL;
