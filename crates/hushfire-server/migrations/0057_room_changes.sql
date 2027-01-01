-- What's changed of a room's setup for its games (docs/adr/0102-setups-of-your-own.md). Nothing, in most rooms. Whether its game
-- can still be played that way is for its table to say.
ALTER TABLE rooms ADD COLUMN changes jsonb;
