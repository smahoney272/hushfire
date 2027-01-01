-- The countries whose people have stricter safety settings (ADR 0175), a row for each time they were set. The one with
-- the highest version is in force. As with safety_settings, the server can only add rows, and what changed is in the
-- audit log.
CREATE TABLE country_settings (
    tenant    text        NOT NULL,
    version   bigint      NOT NULL CHECK (version > 0),
    -- By ISO 3166-1 alpha-2 code, each with only the settings that are stricter for it.
    countries jsonb       NOT NULL CHECK (jsonb_typeof(countries) = 'object'),
    set_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, version)
);

ALTER TABLE country_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE country_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON country_settings
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT ON country_settings TO hushfire_server;
