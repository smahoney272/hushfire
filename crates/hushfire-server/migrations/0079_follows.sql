-- Whose games someone wants to hear of (docs/adr/0133-follows.md): everyone's in a space, or one person's there. Someone can
-- go by another name in each space, so following them in one says nothing of the others.
CREATE TABLE follows (
    tenant  text NOT NULL,
    id      uuid NOT NULL DEFAULT gen_random_uuid(),
    account uuid NOT NULL,
    space   uuid NOT NULL,
    person  uuid,
    since   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE NULLS NOT DISTINCT (tenant, account, space, person),
    CHECK (account <> person),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, person) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, space) REFERENCES scopes (tenant, id) ON DELETE CASCADE
);
CREATE INDEX follows_space ON follows (tenant, space, person);
CREATE INDEX follows_person ON follows (tenant, person);

ALTER TABLE follows ENABLE ROW LEVEL SECURITY;
ALTER TABLE follows FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON follows
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON follows TO hushfire_server;

-- Whether a saved search tells its owner of new games in their news.
ALTER TABLE saved_searches ADD COLUMN tells boolean NOT NULL DEFAULT false;
GRANT UPDATE (tells) ON saved_searches TO hushfire_server;

-- When those who'd want to know were told of a listing. Nobody's told of those that are here already.
ALTER TABLE listings ADD COLUMN announced_at timestamptz DEFAULT now();
ALTER TABLE listings ALTER COLUMN announced_at DROP DEFAULT;
GRANT UPDATE (announced_at) ON listings TO hushfire_server;
CREATE INDEX listings_to_announce ON listings (tenant, made_at) WHERE announced_at IS NULL;

ALTER TABLE news DROP CONSTRAINT news_kind_check;
ALTER TABLE news ADD CONSTRAINT news_kind_check CHECK (kind IN (
    'offered', 'invited', 'accepted', 'waitlisted', 'refused', 'missed', 'asked', 'check', 'soon', 'moved', 'removed',
    'listed', 'found'));
