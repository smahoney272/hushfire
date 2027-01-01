-- Listed games that repeat (docs/adr/0138-games-that-repeat.md). One session is listed at a time, as a listing of its own.
CREATE TABLE game_series (
    tenant      text        NOT NULL,
    id          uuid        NOT NULL DEFAULT gen_random_uuid(),
    -- The space or group the games are in.
    scope       uuid        NOT NULL,
    made_by     uuid        NOT NULL,
    -- How many weeks apart they are.
    weeks       smallint    NOT NULL CHECK (weeks BETWEEN 1 AND 4),
    -- When the first starts, on a clock in the time zone, so that a game at eight is at eight all year.
    starts      timestamp   NOT NULL,
    zone        text        NOT NULL,
    -- Which was listed last, counting from the first, which is 0.
    session     integer     NOT NULL DEFAULT 0,
    -- What the next one says, and where people meet.
    says        jsonb       NOT NULL,
    address     text,
    -- The action that hid one of its games. No more are listed unless that's undone.
    hidden_by   uuid,
    -- Why the next one couldn't be listed, and since when, if it couldn't.
    stuck       jsonb,
    stuck_since timestamptz,
    -- When that was last tried.
    tried_at    timestamptz,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, scope) REFERENCES scopes (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, made_by) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, hidden_by) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE
);
CREATE INDEX game_series_scope ON game_series (tenant, scope);
CREATE INDEX game_series_made_by ON game_series (tenant, made_by);
CREATE INDEX game_series_hidden_by ON game_series (tenant, hidden_by) WHERE hidden_by IS NOT NULL;

ALTER TABLE game_series ENABLE ROW LEVEL SECURITY;
ALTER TABLE game_series FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON game_series
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON game_series TO hushfire_server;
GRANT UPDATE (starts, session, says, address, hidden_by, stuck, stuck_since, tried_at) ON game_series TO hushfire_server;

ALTER TABLE listings
    ADD COLUMN series uuid,
    ADD FOREIGN KEY (tenant, series) REFERENCES game_series (tenant, id) ON DELETE SET NULL (series);
CREATE INDEX listings_series ON listings (tenant, series) WHERE series IS NOT NULL;
GRANT UPDATE (series) ON listings TO hushfire_server;
