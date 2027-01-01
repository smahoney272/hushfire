-- Accounts whose packs don't wait for an operator (docs/adr/0146-trusted-pack-publishers.md).
CREATE TABLE pack_publishers (
    tenant     text        NOT NULL,
    account    uuid        NOT NULL,
    trusted_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, account),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE pack_publishers ENABLE ROW LEVEL SECURITY;
ALTER TABLE pack_publishers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON pack_publishers
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON pack_publishers TO hushfire_server;
