-- The rule changes a room's games are played with (docs/adr/0080-game-modifiers.md), by their
-- identifiers in the game's pack.
ALTER TABLE rooms ADD COLUMN modifiers text[] NOT NULL DEFAULT '{}';
