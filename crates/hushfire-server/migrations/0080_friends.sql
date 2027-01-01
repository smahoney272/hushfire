-- Friends, and those who asked to be (docs/adr/0134-friends.md). Each of the two has a row of their own, with what they
-- knew the other as when it was made: nobody's told a name the other goes by elsewhere.
CREATE TABLE friends (
    tenant   text NOT NULL,
    id       uuid NOT NULL DEFAULT gen_random_uuid(),
    account  uuid NOT NULL,
    friend   uuid NOT NULL,
    known_as text NOT NULL,
    -- Whether this account asked, was asked, said no, or is friends. Whoever asked isn't told of a no.
    state    text NOT NULL CHECK (state IN ('asked', 'asking', 'declined', 'friends')),
    since    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, account, friend),
    CHECK (account <> friend),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, friend) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX friends_friend ON friends (tenant, friend);

-- Whom someone played with lately, and what they were called in the last of those games.
CREATE TABLE tablemates (
    tenant    text NOT NULL,
    id        uuid NOT NULL DEFAULT gen_random_uuid(),
    account   uuid NOT NULL,
    mate      uuid NOT NULL,
    known_as  text NOT NULL,
    played_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, account, mate),
    CHECK (account <> mate),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, mate) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX tablemates_mate ON tablemates (tenant, mate);

ALTER TABLE friends ENABLE ROW LEVEL SECURITY;
ALTER TABLE friends FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON friends
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (state, since) ON friends TO hushfire_server;

ALTER TABLE tablemates ENABLE ROW LEVEL SECURITY;
ALTER TABLE tablemates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON tablemates
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (known_as, played_at) ON tablemates TO hushfire_server;

-- News of friends is about a person, and what's in its title is what they're known as.
ALTER TABLE news ADD COLUMN friend uuid;
ALTER TABLE news ADD FOREIGN KEY (tenant, friend) REFERENCES accounts (tenant, id) ON DELETE CASCADE;
ALTER TABLE news ADD UNIQUE (tenant, account, friend, kind);
CREATE INDEX news_friend ON news (tenant, friend);
GRANT UPDATE (title) ON news TO hushfire_server;
ALTER TABLE news DROP CONSTRAINT news_kind_check;
ALTER TABLE news DROP CONSTRAINT news_check;
ALTER TABLE news DROP CONSTRAINT news_check1;
ALTER TABLE news ADD CONSTRAINT news_kind_check CHECK (kind IN (
    'offered', 'invited', 'accepted', 'waitlisted', 'refused', 'missed', 'asked', 'check', 'soon', 'moved', 'removed',
    'listed', 'found', 'befriend', 'befriended'));
ALTER TABLE news ADD CONSTRAINT news_about_check CHECK (CASE
    WHEN kind = 'removed' THEN listing IS NULL AND friend IS NULL AND title IS NOT NULL AND starts_at IS NOT NULL
    WHEN kind IN ('befriend', 'befriended') THEN
        listing IS NULL AND friend IS NOT NULL AND title IS NOT NULL AND starts_at IS NULL
    ELSE listing IS NOT NULL AND friend IS NULL AND title IS NULL AND starts_at IS NULL END);
