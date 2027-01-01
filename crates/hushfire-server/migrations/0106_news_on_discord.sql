-- News by Discord message, for whoever would rather have it there than by email (docs/adr/0160-news-by-discord-message.md).
ALTER TABLE news_choices ADD COLUMN way text NOT NULL DEFAULT 'email' CHECK (way IN ('email', 'discord'));
-- Whether Discord has said that our bot can't write to them. Nothing more is sent until they choose again.
ALTER TABLE news_choices ADD COLUMN refused boolean NOT NULL DEFAULT false;
GRANT UPDATE (way, refused) ON news_choices TO hushfire_server;
