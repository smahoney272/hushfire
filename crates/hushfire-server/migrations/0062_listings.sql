-- Games listed for people outside the space they're in (docs/adr/0113-public-listings.md).

-- Whether a space's games can be. Its owner says so first, since a listing shows strangers its name.
ALTER TABLE scopes ADD COLUMN lists_games boolean NOT NULL DEFAULT false;
ALTER TABLE scopes ADD CONSTRAINT scopes_lists_games CHECK (NOT lists_games OR kind = 'space');
GRANT UPDATE (lists_games) ON scopes TO hushfire_server;

CREATE TABLE listings (
    tenant    text        NOT NULL,
    id        uuid        NOT NULL DEFAULT gen_random_uuid(),
    -- The space or group the game is in.
    scope     uuid        NOT NULL,
    -- Who runs it, and made this.
    made_by   uuid        NOT NULL,
    starts_at timestamptz NOT NULL,
    -- What it says, as the app wrote it. The time is only above.
    says      jsonb       NOT NULL,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, scope) REFERENCES scopes (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, made_by) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX listings_starts_at ON listings (tenant, starts_at, id);
CREATE INDEX listings_scope ON listings (tenant, scope);
CREATE INDEX listings_made_by ON listings (tenant, made_by);

ALTER TABLE listings ENABLE ROW LEVEL SECURITY;
ALTER TABLE listings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON listings
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (starts_at, says) ON listings TO hushfire_server;
