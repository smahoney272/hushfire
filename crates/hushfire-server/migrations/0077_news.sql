-- What's happened that someone would want to know (docs/adr/0131-news.md). There's one of each kind for each game, which is
-- new again if it happens again.
CREATE TABLE news (
    tenant    text NOT NULL,
    id        uuid NOT NULL DEFAULT gen_random_uuid(),
    account   uuid NOT NULL,
    kind      text NOT NULL CHECK (kind IN ('offered', 'invited', 'accepted', 'waitlisted', 'refused', 'missed', 'asked',
                                            'check', 'soon', 'moved', 'removed')),
    listing   uuid,
    -- What a game that's gone was called, since there's nothing left to look it up in.
    title     text,
    starts_at timestamptz,
    at        timestamptz NOT NULL DEFAULT now(),
    seen_at   timestamptz,
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, account, listing, kind),
    CHECK ((kind = 'removed') = (listing IS NULL)),
    CHECK ((kind = 'removed') = (title IS NOT NULL AND starts_at IS NOT NULL)),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, listing) REFERENCES listings (tenant, id) ON DELETE CASCADE
);
CREATE INDEX news_account ON news (tenant, account, at);
CREATE INDEX news_listing ON news (tenant, listing);

ALTER TABLE news ENABLE ROW LEVEL SECURITY;
ALTER TABLE news FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON news
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON news TO hushfire_server;
GRANT UPDATE (id, at, seen_at) ON news TO hushfire_server;
