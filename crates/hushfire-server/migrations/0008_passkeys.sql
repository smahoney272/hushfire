-- Passkeys (docs/adr/0026-accounts-and-sign-in.md).
--
-- A passkey is a sign-in method whose subject is its credential id, in hex. This table keeps what
-- checking it needs: the credential as `webauthn-rs` stores it, which holds a public key and a
-- counter and nothing secret, and the name its owner gave it.

CREATE TABLE passkeys (
    tenant     text  NOT NULL,
    method     uuid  NOT NULL,
    credential jsonb NOT NULL,
    name       text  NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    PRIMARY KEY (tenant, method),
    FOREIGN KEY (tenant, method) REFERENCES account_methods (tenant, id) ON DELETE CASCADE
);

ALTER TABLE passkeys ENABLE ROW LEVEL SECURITY;
ALTER TABLE passkeys FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON passkeys
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, UPDATE, DELETE ON passkeys TO hushfire_server;
