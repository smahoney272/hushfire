-- How often each setup in the directory has been played, and who can like it (docs/adr/0143-likes-and-plays.md). A setup is
-- known by the SHA-256 of what's played, in hexadecimal, whatever it's called.
CREATE TABLE setup_plays (
    tenant text    NOT NULL,
    played text    NOT NULL,
    game   text    NOT NULL,
    times  integer NOT NULL DEFAULT 1,
    PRIMARY KEY (tenant, played)
);

CREATE TABLE setup_players (
    tenant  text    NOT NULL,
    played  text    NOT NULL,
    account uuid    NOT NULL,
    liked   boolean NOT NULL DEFAULT false,
    PRIMARY KEY (tenant, played, account),
    FOREIGN KEY (tenant, played) REFERENCES setup_plays (tenant, played) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX setup_players_account ON setup_players (tenant, account);

ALTER TABLE setup_plays ENABLE ROW LEVEL SECURITY;
ALTER TABLE setup_plays FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON setup_plays
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (times) ON setup_plays TO hushfire_server;

ALTER TABLE setup_players ENABLE ROW LEVEL SECURITY;
ALTER TABLE setup_players FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON setup_players
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (liked) ON setup_players TO hushfire_server;
