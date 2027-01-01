-- Accounts and sign-in (docs/adr/0026-accounts-and-sign-in.md).
--
-- Every table carries `tenant`, and every key and reference includes it, with its row-level
-- security policy and its grant here (ADR 0027). Secrets are never stored: sessions, email codes
-- and recovery codes are kept as SHA-256 hashes.
--
-- Times are the database's own clock (`now()`), so every server agrees on when a session or a code
-- runs out.

CREATE TABLE accounts (
    tenant       text        NOT NULL,
    id           uuid        NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    -- Set while the account waits to be deleted. Its sessions are gone and it can't be found;
    -- signing in again clears it. The sweep deletes it once this has passed.
    deletion_due timestamptz,
    -- The month and year of birth, so the band rolls over on birthdays. Never sent to any screen.
    born_year    smallint    NOT NULL,
    born_month   smallint    NOT NULL CHECK (born_month BETWEEN 1 AND 12),
    -- As safety::AgeBand and safety::AgeGiven store them.
    age_band     text        NOT NULL,
    age_given    text        NOT NULL,
    -- A rough country, as an ISO 3166-1 alpha-2 code, once something gives one.
    country      text        CHECK (country ~ '^[A-Z]{2}$'),
    PRIMARY KEY (tenant, id)
);
CREATE INDEX accounts_deletion_due ON accounts (tenant, deletion_due)
    WHERE deletion_due IS NOT NULL;

-- One row for each way into an account. A subject belongs to at most one account in a tenant.
CREATE TABLE account_methods (
    tenant       text        NOT NULL,
    id           uuid        NOT NULL,
    account      uuid        NOT NULL,
    -- `email`, `passkey` or `discord`.
    kind         text        NOT NULL CHECK (kind IN ('email', 'passkey', 'discord')),
    -- A normalised email address, a passkey's credential id, or a Discord user id.
    subject      text        NOT NULL,
    added_at     timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz,
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, kind, subject),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX account_methods_account ON account_methods (tenant, account);

CREATE TABLE sessions (
    tenant       text        NOT NULL,
    -- SHA-256 of the token in the browser's cookie.
    token_hash   bytea       NOT NULL,
    -- What the account's settings call it, to end it. Not a secret.
    id           uuid        NOT NULL,
    account      uuid        NOT NULL,
    created_at   timestamptz NOT NULL DEFAULT now(),
    last_used_at timestamptz NOT NULL DEFAULT now(),
    -- At most a year after it began. It also ends after 30 days unused.
    expires_at   timestamptz NOT NULL,
    -- `phone`, `tablet`, `computer` or `unknown`, from the browser's description of itself.
    device       text        NOT NULL,
    PRIMARY KEY (tenant, token_hash),
    UNIQUE (tenant, id),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX sessions_account ON sessions (tenant, account);

-- A code sent by email: to sign in or sign up, or to add an address to an account.
CREATE TABLE email_challenges (
    tenant      text        NOT NULL,
    id          uuid        NOT NULL,
    -- SHA-256 of the id and the code together.
    secret_hash bytea       NOT NULL,
    -- The normalised address it was sent to.
    address     text        NOT NULL,
    -- Set when the code adds an address to this signed-in account, rather than signing in.
    account     uuid,
    created_at  timestamptz NOT NULL DEFAULT now(),
    expires_at  timestamptz NOT NULL,
    tries_left  smallint    NOT NULL CHECK (tries_left >= 0),
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX email_challenges_expires_at ON email_challenges (tenant, expires_at);

CREATE TABLE recovery_codes (
    tenant    text        NOT NULL,
    account   uuid        NOT NULL,
    -- SHA-256 of the code. Codes are long and random, so a hash finds the account by itself.
    code_hash bytea       NOT NULL,
    used_at   timestamptz,
    PRIMARY KEY (tenant, code_hash),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX recovery_codes_account ON recovery_codes (tenant, account);

-- Tenant ids look the same here as in rooms.
ALTER TABLE accounts
    ADD CONSTRAINT accounts_tenant_id CHECK (tenant ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(tenant) <= 32);

ALTER TABLE accounts ENABLE ROW LEVEL SECURITY;
ALTER TABLE accounts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON accounts
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE account_methods ENABLE ROW LEVEL SECURITY;
ALTER TABLE account_methods FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON account_methods
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE sessions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON sessions
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE email_challenges ENABLE ROW LEVEL SECURITY;
ALTER TABLE email_challenges FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON email_challenges
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE recovery_codes ENABLE ROW LEVEL SECURITY;
ALTER TABLE recovery_codes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON recovery_codes
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, UPDATE, DELETE
    ON accounts, account_methods, sessions, email_challenges, recovery_codes
    TO hushfire_server;
