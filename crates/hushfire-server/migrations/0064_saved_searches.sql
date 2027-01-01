-- Searches of the listed games that people save (docs/adr/0114-saved-searches.md).

-- When a listing was made, so a search can say which are new.
ALTER TABLE listings ADD COLUMN made_at timestamptz NOT NULL DEFAULT now();

CREATE TABLE saved_searches (
    tenant     text        NOT NULL,
    id         uuid        NOT NULL DEFAULT gen_random_uuid(),
    account    uuid        NOT NULL,
    -- What its owner calls it. Nobody else sees any of this.
    name       text        NOT NULL,
    wanted     jsonb       NOT NULL,
    -- How far ahead of UTC their clock was, in minutes, for what "today" is.
    utc_offset smallint    NOT NULL,
    -- When they last looked. Listings made since are new.
    seen_at    timestamptz NOT NULL DEFAULT now(),
    -- The hash of its calendar link's secret, if it has a link.
    link_hash  bytea,
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, link_hash),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX saved_searches_account ON saved_searches (tenant, account);

ALTER TABLE saved_searches ENABLE ROW LEVEL SECURITY;
ALTER TABLE saved_searches FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON saved_searches
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (seen_at, link_hash) ON saved_searches TO hushfire_server;
