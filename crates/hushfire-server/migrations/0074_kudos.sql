-- What people thanked each other for after a game (docs/adr/0128-kudos.md). Each person counts once for each thing, so
-- playing together often doesn't run it up.
CREATE TABLE kudos (
    tenant   text NOT NULL,
    given_to uuid NOT NULL,
    -- Kept so they count once, and so a block takes theirs away. Nobody's told who it was.
    given_by uuid NOT NULL,
    kind     text NOT NULL CHECK (kind IN ('welcoming', 'good-teacher', 'good-sport', 'great-narrator')),
    PRIMARY KEY (tenant, given_to, given_by, kind),
    CHECK (given_to <> given_by),
    FOREIGN KEY (tenant, given_to) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, given_by) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX kudos_given_by ON kudos (tenant, given_by);

ALTER TABLE kudos ENABLE ROW LEVEL SECURITY;
ALTER TABLE kudos FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON kudos
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON kudos TO hushfire_server;
