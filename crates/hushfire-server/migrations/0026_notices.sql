-- What operators tell everyone: at most one announcement, and one planned restart, in each instance.
CREATE TABLE notices (
    tenant text        NOT NULL,
    kind   text        NOT NULL CHECK (kind IN ('announcement', 'restart')),
    -- New each time, so people who hid one see the next.
    id     uuid        NOT NULL DEFAULT gen_random_uuid(),
    -- What an announcement says.
    words  text        CHECK (char_length(words) BETWEEN 1 AND 280),
    -- When an announcement ends, if it does, or when the restart is.
    until  timestamptz,
    PRIMARY KEY (tenant, kind),
    CONSTRAINT notices_content CHECK (CASE kind
        WHEN 'announcement' THEN words IS NOT NULL
        ELSE words IS NULL AND until IS NOT NULL
    END)
);

ALTER TABLE notices ENABLE ROW LEVEL SECURITY;
ALTER TABLE notices FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON notices
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON notices TO hushfire_server;
