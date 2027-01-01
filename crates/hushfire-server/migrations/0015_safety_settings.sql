-- The instance's safety settings (docs/design/safety.md section 3), a row for each time they were
-- set. The one with the highest version is in force.
--
-- The server's grant only lets it add rows, so it can't rewrite what the settings were. Two
-- changes at once would add the same version, so the second fails instead of undoing the first.
-- What changed, who changed it and whether that loosened anything is in the audit log.
CREATE TABLE safety_settings (
    tenant    text        NOT NULL,
    version   bigint      NOT NULL CHECK (version > 0),
    -- Every setting by name. One that's missing, because it's newer than the row, has Hushfire's
    -- default.
    settings  jsonb       NOT NULL CHECK (jsonb_typeof(settings) = 'object'),
    -- Whether they came from the instance file. The file is followed until someone changes them in
    -- the app.
    from_file boolean     NOT NULL,
    set_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, version)
);

ALTER TABLE safety_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE safety_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON safety_settings
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT ON safety_settings TO hushfire_server;
