-- Whether a space's listed games are in the instance's public feed, if it has one (ADR 0150).
ALTER TABLE scopes ADD COLUMN in_feed boolean NOT NULL DEFAULT false;
ALTER TABLE scopes ADD CONSTRAINT scopes_in_feed CHECK (NOT in_feed OR lists_games);
GRANT UPDATE (in_feed) ON scopes TO hushfire_server;
