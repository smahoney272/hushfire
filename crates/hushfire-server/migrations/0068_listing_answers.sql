-- What someone who wants a seat in a listed game said to its questions (docs/adr/0116-joining-a-listed-game.md): a list
-- of each question with their answer.
ALTER TABLE listing_seats ADD COLUMN answers jsonb NOT NULL DEFAULT '[]';
GRANT UPDATE (answers) ON listing_seats TO hushfire_server;
