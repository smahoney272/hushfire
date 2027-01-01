-- What someone would rather be dealt (docs/adr/0082-preferences-in-the-deal.md): something simple, and the
-- teams they'd rather not be on, by their identifiers in the game's pack.
ALTER TABLE room_people ADD COLUMN rather_simple boolean NOT NULL DEFAULT false;
ALTER TABLE room_people ADD COLUMN rather_not text[] NOT NULL DEFAULT '{}';
