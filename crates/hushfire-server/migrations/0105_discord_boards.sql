-- Listed games posted to a channel on Discord (docs/adr/0159-listings-on-discord.md).

-- The channel a space has its listed games posted to, on somebody's Discord server.
CREATE TABLE discord_boards (
    tenant       text    NOT NULL,
    scope        uuid    NOT NULL,
    -- Only a space has one, which this makes the reference check.
    scope_kind   text    NOT NULL GENERATED ALWAYS AS ('space') STORED,
    guild        text    NOT NULL,
    guild_name   text    NOT NULL,
    channel      text    NOT NULL,
    channel_name text    NOT NULL,
    -- Whether Discord last refused to let the bot post there.
    refused      boolean NOT NULL DEFAULT false,
    PRIMARY KEY (tenant, scope),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE
);
ALTER TABLE discord_boards ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_boards FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_boards
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, UPDATE, DELETE ON discord_boards TO hushfire_server;

-- The posts there. There's no reference to the game or the space, so that one can still be deleted from Discord once
-- either is gone.
CREATE TABLE discord_posts (
    tenant  text NOT NULL,
    listing uuid NOT NULL,
    channel text NOT NULL,
    message text NOT NULL,
    said    text NOT NULL,
    PRIMARY KEY (tenant, listing, channel)
);
ALTER TABLE discord_posts ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_posts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_posts
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, UPDATE, DELETE ON discord_posts TO hushfire_server;
