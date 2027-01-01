-- Leagues a space runs, who's in each, and how their games went (docs/adr/0145-leagues.md).
CREATE TABLE leagues (
    tenant     text        NOT NULL,
    id         uuid        NOT NULL DEFAULT gen_random_uuid(),
    scope      uuid        NOT NULL,
    -- Only a space has them, which this makes the reference check.
    scope_kind text        NOT NULL GENERATED ALWAYS AS ('space') STORED,
    name       text        NOT NULL,
    -- The season being played.
    season     integer     NOT NULL DEFAULT 1,
    made_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, id, scope),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE
);
CREATE INDEX leagues_scope ON leagues (tenant, scope);

-- Leaving the space leaves its leagues.
CREATE TABLE league_players (
    tenant  text NOT NULL,
    league  uuid NOT NULL,
    account uuid NOT NULL,
    scope   uuid NOT NULL,
    PRIMARY KEY (tenant, league, account),
    FOREIGN KEY (tenant, league, scope) REFERENCES leagues (tenant, id, scope) ON DELETE CASCADE,
    FOREIGN KEY (tenant, scope, account)
        REFERENCES scope_members (tenant, scope, account) ON DELETE CASCADE
);
CREATE INDEX league_players_account ON league_players (tenant, scope, account);

-- A room is deleted long before a season ends, so this only names it.
CREATE TABLE league_results (
    tenant  text    NOT NULL,
    league  uuid    NOT NULL,
    account uuid    NOT NULL,
    room    text    NOT NULL,
    game    integer NOT NULL,
    season  integer NOT NULL,
    won     boolean NOT NULL,
    PRIMARY KEY (tenant, league, account, room, game),
    FOREIGN KEY (tenant, league, account)
        REFERENCES league_players (tenant, league, account) ON DELETE CASCADE
);

-- The league a room's games count in.
ALTER TABLE rooms ADD COLUMN league uuid;
ALTER TABLE rooms ADD CONSTRAINT rooms_league
    FOREIGN KEY (tenant, league) REFERENCES leagues (tenant, id) ON DELETE SET NULL (league);
CREATE INDEX rooms_league_index ON rooms (tenant, league) WHERE league IS NOT NULL;

ALTER TABLE leagues ENABLE ROW LEVEL SECURITY;
ALTER TABLE leagues FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON leagues
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (season) ON leagues TO hushfire_server;

ALTER TABLE league_players ENABLE ROW LEVEL SECURITY;
ALTER TABLE league_players FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON league_players
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON league_players TO hushfire_server;

ALTER TABLE league_results ENABLE ROW LEVEL SECURITY;
ALTER TABLE league_results FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON league_results
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (won) ON league_results TO hushfire_server;
