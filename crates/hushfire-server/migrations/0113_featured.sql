-- When whoever runs a place chose to feature a game listed there (docs/adr/0180-before-a-listed-game.md).
ALTER TABLE listings ADD COLUMN featured_at timestamptz;
GRANT UPDATE (featured_at) ON listings TO hushfire_server;
