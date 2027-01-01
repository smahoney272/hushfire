-- How a game went, for those who were in it and whoever its space lets see (docs/adr/0152-recaps.md).

-- Who can see how a space's games went: nobody, those who were in one, or every member too. It's the space's for its groups.
ALTER TABLE scopes ADD COLUMN recaps text NOT NULL DEFAULT 'players';
ALTER TABLE scopes ADD CONSTRAINT scopes_recaps CHECK (recaps IN ('nobody', 'players', 'members'));
GRANT UPDATE (recaps) ON scopes TO hushfire_server;

ALTER TABLE past_games
    -- The space or group it was played in.
    ADD COLUMN scope uuid,
    -- Whether its players were told, before it, that members can see how it went.
    ADD COLUMN for_members boolean NOT NULL DEFAULT false,
    ADD FOREIGN KEY (tenant, scope) REFERENCES scopes (tenant, id) ON DELETE SET NULL (scope);
CREATE INDEX past_games_scope ON past_games (tenant, scope, started_at DESC) WHERE scope IS NOT NULL;

-- Which seat each line is about, to say who was who.
ALTER TABLE past_seats ADD COLUMN seat smallint;

-- The game itself: its rules, its seed and everything decided in it, by seat. Nothing anyone wrote is in it.
CREATE TABLE past_logs (
    tenant text NOT NULL,
    past   uuid NOT NULL,
    log    text NOT NULL,
    -- When it's deleted, if anyone under 18 could be in it.
    until  timestamptz,
    PRIMARY KEY (tenant, past),
    FOREIGN KEY (tenant, past) REFERENCES past_games (tenant, id) ON DELETE CASCADE
);
CREATE INDEX past_logs_until ON past_logs (tenant, until) WHERE until IS NOT NULL;
ALTER TABLE past_logs ENABLE ROW LEVEL SECURITY;
ALTER TABLE past_logs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON past_logs
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON past_logs TO hushfire_server;
