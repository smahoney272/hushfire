-- The voice channels our bot made for a room's side rooms on Discord: each side room's number, and Discord's id for its channel
-- (docs/adr/0111-discord-voice-bot.md).
ALTER TABLE discord_tables ADD COLUMN rooms jsonb NOT NULL DEFAULT '{}';
