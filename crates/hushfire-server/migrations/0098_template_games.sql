-- What became of the games someone listed from each template, for them alone (docs/adr/0155-narrator-insights.md).

ALTER TABLE listings
    -- What it was made from.
    ADD COLUMN template uuid,
    ADD FOREIGN KEY (tenant, template) REFERENCES listing_templates (tenant, id) ON DELETE SET NULL (template);
CREATE INDEX listings_template ON listings (tenant, template) WHERE template IS NOT NULL;
ALTER TABLE game_series
    ADD COLUMN template uuid,
    ADD FOREIGN KEY (tenant, template) REFERENCES listing_templates (tenant, id) ON DELETE SET NULL (template);
CREATE INDEX game_series_template ON game_series (tenant, template) WHERE template IS NOT NULL;

-- One for each listing whose maker keeps their games, written when the listing goes. It says how many, and not who.
CREATE TABLE template_games (
    tenant    text        NOT NULL,
    -- The listing is gone by now, so this isn't a foreign key.
    listing   uuid        NOT NULL,
    account   uuid        NOT NULL,
    template  uuid        NOT NULL,
    starts_at timestamptz NOT NULL,
    seats     integer     NOT NULL,
    taken     integer     NOT NULL,
    came      integer     NOT NULL,
    gave_up   integer     NOT NULL,
    absent    integer     NOT NULL,
    PRIMARY KEY (tenant, listing),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, template) REFERENCES listing_templates (tenant, id) ON DELETE CASCADE
);
CREATE INDEX template_games_account ON template_games (tenant, account);
CREATE INDEX template_games_template ON template_games (tenant, template);
ALTER TABLE template_games ENABLE ROW LEVEL SECURITY;
ALTER TABLE template_games FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON template_games
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON template_games TO hushfire_server;

-- The listing a game was played for, to know which template it came from.
ALTER TABLE past_games ADD COLUMN listing uuid;
CREATE INDEX past_games_listing ON past_games (tenant, listing) WHERE listing IS NOT NULL;
