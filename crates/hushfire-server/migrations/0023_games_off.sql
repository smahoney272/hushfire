-- The games an operator has turned off in the console, of those the instance file enables. Turned off
-- and not on, so that a game added to the file later is offered.
CREATE TABLE games_off (
    tenant text        NOT NULL,
    -- Its id in the games' catalog, such as `werewolf`.
    game   text        NOT NULL,
    off_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, game)
);

ALTER TABLE games_off ENABLE ROW LEVEL SECURITY;
ALTER TABLE games_off FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON games_off
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON games_off TO hushfire_server;
