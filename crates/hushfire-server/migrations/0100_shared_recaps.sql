-- Sharing how a game went with anyone who has its link (docs/adr/0156-sharing-a-recap.md).

-- A space can let anyone with a link look back on its games, as well as its members.
ALTER TABLE scopes DROP CONSTRAINT scopes_recaps;
ALTER TABLE scopes ADD CONSTRAINT scopes_recaps CHECK (recaps IN ('nobody', 'players', 'members', 'anyone'));

-- Whether its players were told, before it, that it could be shared.
ALTER TABLE past_games ADD COLUMN for_anyone boolean NOT NULL DEFAULT false;

-- The secret in its link, if someone who was in it made one. It goes with the game.
ALTER TABLE past_logs ADD COLUMN link text;
CREATE UNIQUE INDEX past_logs_link ON past_logs (tenant, link) WHERE link IS NOT NULL;
GRANT UPDATE (link) ON past_logs TO hushfire_server;
