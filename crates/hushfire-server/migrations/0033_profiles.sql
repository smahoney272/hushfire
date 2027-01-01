-- What an account is called unless it chooses otherwise somewhere, its pronouns and its picture, and the
-- names it had before (docs/adr/0059-profiles.md).

CREATE TABLE profiles (
    tenant text NOT NULL,
    account uuid NOT NULL,
    name text CHECK (length(name) BETWEEN 1 AND 80),
    pronouns text CHECK (length(pronouns) BETWEEN 1 AND 80),
    -- Who's shown the pronouns.
    pronouns_for text NOT NULL DEFAULT 'everyone'
        CHECK (pronouns_for IN ('everyone', 'spaces', 'nobody')),
    -- One of the pictures the app has. Nothing for the one made from their name.
    picture text CHECK (length(picture) BETWEEN 1 AND 40),
    PRIMARY KEY (tenant, account),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

-- Only the instance's moderators read these, from a case, which is logged.
CREATE TABLE past_names (
    tenant text NOT NULL,
    id uuid NOT NULL DEFAULT gen_random_uuid(),
    account uuid NOT NULL,
    -- The space they were called this in. Nothing for their profile.
    scope uuid,
    name text NOT NULL,
    -- When they stopped being called it.
    until timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, scope) REFERENCES scopes (tenant, id) ON DELETE CASCADE
);
CREATE INDEX past_names_account ON past_names (tenant, account, until);

ALTER TABLE profiles ENABLE ROW LEVEL SECURITY;
ALTER TABLE profiles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON profiles
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE past_names ENABLE ROW LEVEL SECURITY;
ALTER TABLE past_names FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON past_names
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, UPDATE, DELETE ON profiles TO hushfire_server;
GRANT SELECT, INSERT, DELETE ON past_names TO hushfire_server;

-- The picture they had when they came in, which stays the same until they leave.
ALTER TABLE room_people ADD COLUMN picture text CHECK (length(picture) BETWEEN 1 AND 40);
