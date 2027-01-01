-- How long before a listed game giving up a seat goes on someone's record (docs/adr/0130-a-spaces-cut-off.md).
ALTER TABLE scopes ADD COLUMN late_hours smallint NOT NULL DEFAULT 24;
ALTER TABLE scopes ADD CONSTRAINT scopes_late_hours CHECK (late_hours IN (2, 6, 12, 24, 48));
GRANT UPDATE (late_hours) ON scopes TO hushfire_server;
-- What it was when the game was listed, since that's what people were told when they took a seat.
ALTER TABLE listings ADD COLUMN late_hours smallint NOT NULL DEFAULT 24;
