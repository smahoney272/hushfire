-- Waiting for enough people to play a game the rules run (docs/adr/0126-matchmaking.md).

-- Who's waiting, and whom they were put together with. A row is replaced when they wait again, and goes a day after.
CREATE TABLE quick_play (
    tenant     text        NOT NULL,
    account    uuid        NOT NULL,
    -- They play with people who want the same three.
    game       text        NOT NULL,
    audience   text        NOT NULL,
    language   text        NOT NULL,
    since      timestamptz NOT NULL DEFAULT now(),
    -- When their app last asked. They're waiting only while it does.
    seen_at    timestamptz NOT NULL DEFAULT now(),
    -- The same for everyone who was put together, once they are.
    party      uuid,
    matched_at timestamptz,
    PRIMARY KEY (tenant, account),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    CHECK ((party IS NULL) = (matched_at IS NULL))
);
CREATE INDEX quick_play_waiting ON quick_play (tenant, game, audience, language) WHERE party IS NULL;

ALTER TABLE quick_play ENABLE ROW LEVEL SECURITY;
ALTER TABLE quick_play FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON quick_play
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (game, audience, language, since, seen_at, party, matched_at)
    ON quick_play TO hushfire_server;

-- The room of people who were put together, which only they can come into. The first of them to come opens it, and there
-- can't be two.
ALTER TABLE rooms ADD COLUMN party uuid;
CREATE UNIQUE INDEX rooms_party ON rooms (tenant, party) WHERE party IS NOT NULL;
