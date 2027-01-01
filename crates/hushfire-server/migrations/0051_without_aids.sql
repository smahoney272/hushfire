-- Rooms whose players do without some aids, such as notes (docs/adr/0098-rooms-without-aids.md). Each is
-- by its name in the protocol.
ALTER TABLE rooms ADD COLUMN without text[] NOT NULL DEFAULT '{}';
