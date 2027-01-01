-- Asking whoever has a seat in a listed game whether they're still coming (docs/adr/0116-joining-a-listed-game.md).

-- When they last said they are, which taking the seat does too.
ALTER TABLE listing_seats ADD COLUMN coming_at timestamptz;
GRANT UPDATE (coming_at) ON listing_seats TO hushfire_server;

-- When the seats of those who haven't said so are let go, if whoever runs the game chose that.
ALTER TABLE listings ADD COLUMN answer_by timestamptz;
GRANT UPDATE (answer_by) ON listings TO hushfire_server;
