-- The scope chain below the instance (docs/adr/0055-spaces-and-groups-in-the-database.md): spaces, the
-- groups inside them, who is in each, their roles there, and how each tightens the safety settings.

-- A place in the chain. The instance has no row, because there's one for each tenant.
CREATE TABLE scopes (
    tenant      text        NOT NULL,
    id          uuid        NOT NULL,
    -- `personal` is the space each account has to itself. Nobody else can be in it, and it has no groups.
    kind        text        NOT NULL CHECK (kind IN ('space', 'personal', 'group')),
    -- The space a group is in. Only a `space` can have groups, which `parent_kind` makes the reference check.
    parent      uuid,
    parent_kind text        GENERATED ALWAYS AS (
        CASE WHEN parent IS NOT NULL THEN 'space' END) STORED,
    -- Whose personal space it is.
    account     uuid,
    name        text        CHECK (length(name) BETWEEN 1 AND 80),
    created_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, id, kind),
    UNIQUE (tenant, id, parent),
    UNIQUE (tenant, account),
    FOREIGN KEY (tenant, parent, parent_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    CONSTRAINT scopes_parent CHECK ((kind = 'group') = (parent IS NOT NULL)),
    CONSTRAINT scopes_account CHECK ((kind = 'personal') = (account IS NOT NULL)),
    CONSTRAINT scopes_name CHECK ((kind = 'personal') = (name IS NULL))
);
CREATE INDEX scopes_parent_index ON scopes (tenant, parent) WHERE parent IS NOT NULL;

-- Who is in a space or a group. Someone in a group is in its space, so leaving the space leaves its groups.
CREATE TABLE scope_members (
    tenant    text        NOT NULL,
    scope     uuid        NOT NULL,
    account   uuid        NOT NULL,
    -- As `scopes` has them, which the references check.
    kind      text        NOT NULL CHECK (kind IN ('space', 'group')),
    parent    uuid,
    joined_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, scope, account),
    FOREIGN KEY (tenant, scope, kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE,
    FOREIGN KEY (tenant, scope, parent) REFERENCES scopes (tenant, id, parent) ON DELETE CASCADE,
    FOREIGN KEY (tenant, parent, account)
        REFERENCES scope_members (tenant, scope, account) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    CONSTRAINT scope_members_parent CHECK ((kind = 'group') = (parent IS NOT NULL))
);
CREATE INDEX scope_members_account ON scope_members (tenant, account);
CREATE INDEX scope_members_parent_index ON scope_members (tenant, parent, account)
    WHERE parent IS NOT NULL;

-- The roles members have. Someone can have several, and leaving takes them all.
CREATE TABLE scope_roles (
    tenant   text        NOT NULL,
    scope    uuid        NOT NULL,
    account  uuid        NOT NULL,
    role     text        NOT NULL CHECK (role IN ('owner', 'admin', 'moderator', 'narrator')),
    given_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, scope, account, role),
    FOREIGN KEY (tenant, scope, account)
        REFERENCES scope_members (tenant, scope, account) ON DELETE CASCADE
);

-- What a space or a group asks for on top of the safety settings above it, a row for each time it was
-- set. The latest is in force.
CREATE TABLE scope_settings (
    tenant  text        NOT NULL,
    scope   uuid        NOT NULL,
    version bigint      NOT NULL CHECK (version > 0),
    safety  jsonb       NOT NULL,
    set_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, scope, version),
    FOREIGN KEY (tenant, scope) REFERENCES scopes (tenant, id) ON DELETE CASCADE
);

-- Every account has a personal space, however it's made.
CREATE FUNCTION make_personal_space() RETURNS trigger
LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
BEGIN
    INSERT INTO scopes (tenant, id, kind, account)
        VALUES (NEW.tenant, gen_random_uuid(), 'personal', NEW.id);
    RETURN NULL;
END
$$;
CREATE TRIGGER personal_space AFTER INSERT ON accounts
    FOR EACH ROW EXECUTE FUNCTION make_personal_space();

-- The accounts there already. Forced row-level security hides every tenant's from the owner too, unless
-- it's a superuser, so it's lifted for this one read. Migrations run in a transaction.
ALTER TABLE accounts NO FORCE ROW LEVEL SECURITY;
INSERT INTO scopes (tenant, id, kind, account)
    SELECT tenant, gen_random_uuid(), 'personal', id FROM accounts;
ALTER TABLE accounts FORCE ROW LEVEL SECURITY;

ALTER TABLE scopes ENABLE ROW LEVEL SECURITY;
ALTER TABLE scopes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON scopes
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE scope_members ENABLE ROW LEVEL SECURITY;
ALTER TABLE scope_members FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON scope_members
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE scope_roles ENABLE ROW LEVEL SECURITY;
ALTER TABLE scope_roles FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON scope_roles
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE scope_settings ENABLE ROW LEVEL SECURITY;
ALTER TABLE scope_settings FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON scope_settings
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

-- Nobody can move a group, or turn one kind of place into another. Settings are only added to.
GRANT SELECT, INSERT, DELETE, UPDATE (name) ON scopes TO hushfire_server;
GRANT SELECT, INSERT, DELETE ON scope_members, scope_roles TO hushfire_server;
GRANT SELECT, INSERT ON scope_settings TO hushfire_server;
