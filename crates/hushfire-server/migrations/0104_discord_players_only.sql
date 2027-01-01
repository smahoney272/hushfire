-- The role that lets people see a room's channels on Discord, where whoever chose the server keeps them to those who play
-- (docs/adr/0111-discord-voice-bot.md).
ALTER TABLE discord_tables ADD COLUMN role text;
