-- Roles a space makes for itself, and its own names for the built-in ones
-- (docs/adr/0061-custom-roles.md). Its groups use them too.

CREATE TABLE custom_roles (
    tenant     text        NOT NULL,
    id         uuid        NOT NULL,
    scope      uuid        NOT NULL,
    -- Only a space has them, which this makes the reference check.
    scope_kind text        NOT NULL GENERATED ALWAYS AS ('space') STORED,
    name       text        NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    -- Names that look the same have the same one.
    name_key   text        NOT NULL,
    can        text[]      NOT NULL CHECK (can <@ ARRAY[
        'run-games', 'moderate', 'manage-members', 'change-settings', 'add-groups', 'read-log']),
    made_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, scope, name_key),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE
);

-- Who has one, in the space or in one of its groups. Leaving takes them all.
CREATE TABLE custom_role_holders (
    tenant   text        NOT NULL,
    scope    uuid        NOT NULL,
    account  uuid        NOT NULL,
    role     uuid        NOT NULL,
    given_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, scope, account, role),
    FOREIGN KEY (tenant, scope, account)
        REFERENCES scope_members (tenant, scope, account) ON DELETE CASCADE,
    FOREIGN KEY (tenant, role) REFERENCES custom_roles (tenant, id) ON DELETE CASCADE
);
CREATE INDEX custom_role_holders_role ON custom_role_holders (tenant, role);

-- What a space calls a built-in role, if not what the app does.
CREATE TABLE role_names (
    tenant     text NOT NULL,
    scope      uuid NOT NULL,
    scope_kind text NOT NULL GENERATED ALWAYS AS ('space') STORED,
    role       text NOT NULL CHECK (role IN ('owner', 'admin', 'moderator', 'narrator')),
    name       text NOT NULL CHECK (length(name) BETWEEN 1 AND 80),
    name_key   text NOT NULL,
    PRIMARY KEY (tenant, scope, role),
    UNIQUE (tenant, scope, name_key),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE
);

ALTER TABLE custom_roles ENABLE ROW LEVEL SECURITY;
ALTER TABLE custom_roles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON custom_roles
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE custom_role_holders ENABLE ROW LEVEL SECURITY;
ALTER TABLE custom_role_holders FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON custom_role_holders
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE role_names ENABLE ROW LEVEL SECURITY;
ALTER TABLE role_names FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON role_names
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON custom_roles, custom_role_holders, role_names TO hushfire_server;
GRANT UPDATE (name, name_key, can) ON custom_roles TO hushfire_server;
