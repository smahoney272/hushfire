-- Online games that are over and whose reveal has been shown (docs/adr/0151-your-games-and-what-others-see.md). There's
-- nobody's name in either table, and nothing anyone wrote.
CREATE TABLE past_games (
    tenant     text        NOT NULL,
    id         uuid        NOT NULL DEFAULT gen_random_uuid(),
    -- The room and which of its games this was, so that going back takes it out again. The room itself is deleted sooner.
    room       text        NOT NULL,
    number     integer     NOT NULL,
    game       text        NOT NULL,
    -- The version of its pack, unless that came with the app.
    pack       text,
    modifiers  text[]      NOT NULL,
    -- What its setup is known by, if it's in the directory.
    setup      text,
    players    smallint    NOT NULL,
    narrated   boolean     NOT NULL,
    -- The sides that won. None if nobody did, or if it was won on points.
    sides      text[]      NOT NULL,
    -- Whether it ended with nobody having won.
    drawn      boolean     NOT NULL,
    started_at timestamptz NOT NULL,
    ended_at   timestamptz NOT NULL,
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, room, number)
);

-- What each seat ended as, and a line for each Narrator who keeps their games. Which seat it was isn't kept.
CREATE TABLE past_seats (
    tenant  text    NOT NULL,
    id      uuid    NOT NULL DEFAULT gen_random_uuid(),
    past    uuid    NOT NULL,
    -- Whoever held it at the end, if they've an account that keeps its games.
    account uuid,
    ran     boolean NOT NULL,
    role    text,
    side    text,
    won     boolean NOT NULL,
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, past, account),
    FOREIGN KEY (tenant, past) REFERENCES past_games (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE SET NULL (account)
);
CREATE INDEX past_seats_account ON past_seats (tenant, account) WHERE account IS NOT NULL;

ALTER TABLE accounts ADD COLUMN keeps_games boolean NOT NULL DEFAULT true;
GRANT UPDATE (keeps_games) ON accounts TO hushfire_server;

ALTER TABLE past_games ENABLE ROW LEVEL SECURITY;
ALTER TABLE past_games FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON past_games
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON past_games TO hushfire_server;

ALTER TABLE past_seats ENABLE ROW LEVEL SECURITY;
ALTER TABLE past_seats FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON past_seats
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (account) ON past_seats TO hushfire_server;
