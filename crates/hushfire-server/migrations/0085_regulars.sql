-- Who comes to a listed game that repeats each time (docs/adr/0139-standing-rosters.md). They're kept a seat in each session
-- until two days before.
CREATE TABLE regulars (
    tenant  text        NOT NULL,
    id      uuid        NOT NULL DEFAULT gen_random_uuid(),
    series  uuid        NOT NULL,
    account uuid        NOT NULL,
    -- What they asked to be called there.
    called  text        NOT NULL,
    since   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, series, account),
    FOREIGN KEY (tenant, series) REFERENCES game_series (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX regulars_account ON regulars (tenant, account);

ALTER TABLE regulars ENABLE ROW LEVEL SECURITY;
ALTER TABLE regulars FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON regulars
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON regulars TO hushfire_server;
