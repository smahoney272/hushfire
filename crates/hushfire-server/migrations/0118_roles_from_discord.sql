-- Roles in a space that follow a Discord server's (docs/adr/0187-roles-from-discord.md).

-- The Discord server a space's roles follow.
CREATE TABLE discord_role_sources (
    tenant     text    NOT NULL,
    scope      uuid    NOT NULL,
    -- Only a space has one, which this makes the reference check.
    scope_kind text    NOT NULL GENERATED ALWAYS AS ('space') STORED,
    guild      text    NOT NULL,
    guild_name text    NOT NULL,
    -- Whether Discord last refused to tell the bot.
    shut_out   boolean NOT NULL DEFAULT false,
    PRIMARY KEY (tenant, scope),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE
);

-- Which role there gives which one here: a built-in one, or one the space made.
CREATE TABLE discord_role_pairs (
    tenant       text NOT NULL,
    scope        uuid NOT NULL,
    role         text CHECK (role = 'narrator'),
    custom       uuid,
    -- Whichever it is.
    gives        text NOT NULL GENERATED ALWAYS AS (coalesce(role, custom::text)) STORED,
    discord_role text NOT NULL,
    discord_name text NOT NULL,
    PRIMARY KEY (tenant, scope, gives),
    CHECK (num_nonnulls(role, custom) = 1),
    FOREIGN KEY (tenant, scope) REFERENCES discord_role_sources (tenant, scope) ON DELETE CASCADE,
    FOREIGN KEY (tenant, custom) REFERENCES custom_roles (tenant, id) ON DELETE CASCADE
);

-- Who has chosen to have their roles follow, and when we last asked Discord about them.
CREATE TABLE discord_role_followers (
    tenant     text        NOT NULL,
    scope      uuid        NOT NULL,
    account    uuid        NOT NULL,
    checked_at timestamptz,
    PRIMARY KEY (tenant, scope, account),
    FOREIGN KEY (tenant, scope) REFERENCES discord_role_sources (tenant, scope) ON DELETE CASCADE,
    FOREIGN KEY (tenant, scope, account)
        REFERENCES scope_members (tenant, scope, account) ON DELETE CASCADE
);
CREATE INDEX discord_role_followers_checked ON discord_role_followers (tenant, checked_at NULLS FIRST);

-- The roles that came from Discord, which are the only ones it takes back. One that somebody has since taken away by
-- hand stays here, so that it isn't given again.
CREATE TABLE discord_roles_given (
    tenant  text NOT NULL,
    scope   uuid NOT NULL,
    account uuid NOT NULL,
    role    text CHECK (role = 'narrator'),
    custom  uuid,
    gives   text NOT NULL GENERATED ALWAYS AS (coalesce(role, custom::text)) STORED,
    PRIMARY KEY (tenant, scope, account, gives),
    CHECK (num_nonnulls(role, custom) = 1),
    FOREIGN KEY (tenant, scope, account)
        REFERENCES discord_role_followers (tenant, scope, account) ON DELETE CASCADE,
    FOREIGN KEY (tenant, custom) REFERENCES custom_roles (tenant, id) ON DELETE CASCADE
);
CREATE INDEX discord_role_pairs_custom ON discord_role_pairs (tenant, custom) WHERE custom IS NOT NULL;
CREATE INDEX discord_roles_given_custom ON discord_roles_given (tenant, custom) WHERE custom IS NOT NULL;

ALTER TABLE discord_role_sources ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_role_sources FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_role_sources
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE discord_role_pairs ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_role_pairs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_role_pairs
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE discord_role_followers ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_role_followers FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_role_followers
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE discord_roles_given ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_roles_given FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_roles_given
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, UPDATE, DELETE ON discord_role_sources TO hushfire_server;
GRANT SELECT, INSERT, DELETE ON discord_role_pairs, discord_roles_given TO hushfire_server;
GRANT SELECT, INSERT, DELETE, UPDATE (checked_at) ON discord_role_followers TO hushfire_server;
