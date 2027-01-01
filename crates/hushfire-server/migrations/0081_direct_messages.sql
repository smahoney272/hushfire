-- Direct messages between two people outside any game (docs/adr/0135-direct-messages.md). Each of the two has a row for
-- their conversation, with what they know the other as. Two people who met in two places have a conversation for each, so
-- that neither says that two names are one person.
CREATE TABLE conversations (
    tenant     text NOT NULL,
    id         uuid NOT NULL,
    account    uuid NOT NULL,
    other      uuid NOT NULL,
    -- The space they met in, or nothing if they met in a game. It can have been deleted since.
    met        uuid,
    known_as   text NOT NULL,
    -- Whether this account began it.
    began      boolean NOT NULL,
    -- Whether it waits for this account to choose to answer, because a stranger wrote.
    waiting    boolean NOT NULL DEFAULT false,
    -- The last message this account has read, and the last it deleted for itself with all before it.
    read_to    bigint NOT NULL DEFAULT 0,
    cleared_to bigint NOT NULL DEFAULT 0,
    opened_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id, account),
    UNIQUE NULLS NOT DISTINCT (tenant, account, other, met),
    CHECK (account <> other),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, other) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX conversations_other ON conversations (tenant, other);

CREATE TABLE direct_messages (
    tenant       text NOT NULL,
    -- Random. The order they were sent in is never told to anyone.
    id           uuid NOT NULL DEFAULT gen_random_uuid(),
    sequence     bigint NOT NULL GENERATED ALWAYS AS IDENTITY,
    conversation uuid NOT NULL,
    writer       uuid NOT NULL,
    words        text NOT NULL CHECK (length(words) BETWEEN 1 AND 500),
    sent_at      timestamptz NOT NULL DEFAULT now(),
    -- Whether its writer took it back. The words stay for moderators.
    removed      boolean NOT NULL DEFAULT false,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, conversation, writer) REFERENCES conversations (tenant, id, account) ON DELETE CASCADE
);
CREATE INDEX direct_messages_in_order ON direct_messages (tenant, conversation, sequence);
CREATE INDEX direct_messages_sent_at ON direct_messages (tenant, sent_at);

ALTER TABLE conversations ENABLE ROW LEVEL SECURITY;
ALTER TABLE conversations FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON conversations
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (waiting, read_to, cleared_to) ON conversations TO hushfire_server;

ALTER TABLE direct_messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE direct_messages FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON direct_messages
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (removed) ON direct_messages TO hushfire_server;

-- The space two friends met in, so that they have one conversation there and as friends.
ALTER TABLE friends ADD COLUMN met uuid;

-- Whether a game is over, though its room still shows it. Nobody sends direct messages from a game that isn't.
ALTER TABLE room_games ADD COLUMN ended boolean NOT NULL DEFAULT false;

ALTER TABLE news DROP CONSTRAINT news_kind_check;
ALTER TABLE news DROP CONSTRAINT news_about_check;
ALTER TABLE news ADD CONSTRAINT news_kind_check CHECK (kind IN (
    'offered', 'invited', 'accepted', 'waitlisted', 'refused', 'missed', 'asked', 'check', 'soon', 'moved', 'removed',
    'listed', 'found', 'befriend', 'befriended', 'messaged'));
ALTER TABLE news ADD CONSTRAINT news_about_check CHECK (CASE
    WHEN kind = 'removed' THEN listing IS NULL AND friend IS NULL AND title IS NOT NULL AND starts_at IS NOT NULL
    WHEN kind IN ('befriend', 'befriended', 'messaged') THEN
        listing IS NULL AND friend IS NOT NULL AND title IS NOT NULL AND starts_at IS NULL
    ELSE listing IS NOT NULL AND friend IS NULL AND title IS NULL AND starts_at IS NULL END);
