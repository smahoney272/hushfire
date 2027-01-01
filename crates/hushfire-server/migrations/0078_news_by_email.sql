-- Which news someone wants by email, and when (docs/adr/0132-news-by-email.md). Nobody has a row until they choose.
CREATE TABLE news_choices (
    tenant      text NOT NULL,
    account     uuid NOT NULL,
    -- How soon for each topic: at-once, daily or never.
    paces       jsonb NOT NULL CHECK (jsonb_typeof(paces) = 'object'),
    -- Hours of their day in which nothing is sent, from the first until the second.
    quiet_from  smallint CHECK (quiet_from BETWEEN 0 AND 23),
    quiet_until smallint CHECK (quiet_until BETWEEN 0 AND 23),
    zone        text NOT NULL,
    -- In every email, to stop them without signing in. It does nothing else.
    stop_key    text NOT NULL,
    -- Nothing from before they chose is sent.
    since       timestamptz NOT NULL DEFAULT now(),
    mailed_at   timestamptz,
    PRIMARY KEY (tenant, account),
    UNIQUE (tenant, stop_key),
    CHECK ((quiet_from IS NULL) = (quiet_until IS NULL)),
    CHECK (quiet_from <> quiet_until),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE news_choices ENABLE ROW LEVEL SECURITY;
ALTER TABLE news_choices FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON news_choices
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON news_choices TO hushfire_server;
GRANT UPDATE (paces, quiet_from, quiet_until, zone, since, mailed_at) ON news_choices TO hushfire_server;

ALTER TABLE news ADD COLUMN mailed_at timestamptz;
GRANT UPDATE (mailed_at) ON news TO hushfire_server;
CREATE INDEX news_to_mail ON news (tenant, account) WHERE seen_at IS NULL AND mailed_at IS NULL;
