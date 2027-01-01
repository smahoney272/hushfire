-- Rooms that talk on Discord (docs/adr/0111-discord-voice-bot.md).

-- The channels our bot made for a room, on somebody's Discord server. There's no reference to the room, so that they can
-- still be deleted from Discord once it's gone.
CREATE TABLE discord_tables (
    tenant     text        NOT NULL,
    room       text        NOT NULL,
    -- Discord's own ids, and what the server is called there.
    guild      text        NOT NULL,
    guild_name text        NOT NULL,
    category   text        NOT NULL,
    -- Not set until each has been made.
    square     text,
    night      text,
    used_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, room)
);
ALTER TABLE discord_tables ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_tables FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_tables
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, UPDATE, DELETE ON discord_tables TO hushfire_server;

-- Those our bot has server-muted for a night and not let speak again yet, by their Discord ids. A row is written before they're muted, so
-- that nobody is left muted if the server stops.
CREATE TABLE discord_mutes (
    tenant text        NOT NULL,
    guild  text        NOT NULL,
    member text        NOT NULL,
    room   text        NOT NULL,
    since  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, guild, member)
);
ALTER TABLE discord_mutes ENABLE ROW LEVEL SECURITY;
ALTER TABLE discord_mutes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON discord_mutes
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, UPDATE, DELETE ON discord_mutes TO hushfire_server;

-- Whether someone has said that they talk on Discord in this room.
ALTER TABLE room_people ADD COLUMN on_discord boolean NOT NULL DEFAULT false;
