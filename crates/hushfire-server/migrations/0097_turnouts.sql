-- How many people came to each listed game, for the stats of the space it was in (docs/adr/0154-space-stats.md). It names
-- nobody. Whoever ran the game isn't counted.
CREATE TABLE turnouts (
    tenant    text        NOT NULL,
    -- The listing goes when this is written, so it isn't a foreign key.
    listing   uuid        NOT NULL,
    -- The space, which a group's games count for too.
    scope     uuid        NOT NULL,
    starts_at timestamptz NOT NULL,
    came      integer     NOT NULL,
    gave_up   integer     NOT NULL,
    absent    integer     NOT NULL,
    PRIMARY KEY (tenant, listing),
    FOREIGN KEY (tenant, scope) REFERENCES scopes (tenant, id) ON DELETE CASCADE
);
CREATE INDEX turnouts_scope ON turnouts (tenant, scope, starts_at);
ALTER TABLE turnouts ENABLE ROW LEVEL SECURITY;
ALTER TABLE turnouts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON turnouts
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON turnouts TO hushfire_server;
