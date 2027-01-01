-- What people write to each other in rooms (docs/adr/0064-chat-in-rooms.md). Words are kept for 30 days,
-- apart from the game's log, like every other free text.

CREATE TABLE room_messages (
    tenant   text        NOT NULL,
    -- Random, so nobody can tell from it how many messages they weren't sent.
    id       uuid        NOT NULL,
    room     text        NOT NULL,
    -- The order they were sent in. It's never told to anyone.
    sequence bigint      NOT NULL GENERATED ALWAYS AS IDENTITY,
    -- The game's channel it's in, and which of the room's games. NULL is the room's own channel.
    game     integer,
    channel  text,
    -- Whose private line with the Narrator it's in.
    line     integer,
    -- Who wrote it, and the seat they had then.
    person   integer     NOT NULL,
    seat     integer,
    account  uuid,
    -- The people who could read it when it was sent, besides the Narrator. NULL is everyone in the room.
    readers  integer[],
    -- Whether its readers aren't told who wrote it.
    unnamed  boolean     NOT NULL DEFAULT false,
    words    text        NOT NULL CHECK (length(words) BETWEEN 1 AND 500),
    sent_at  timestamptz NOT NULL DEFAULT now(),
    -- Who took it down. The words stay for moderators.
    removed  text        CHECK (removed IN ('writer', 'narrator', 'moderator')),
    PRIMARY KEY (tenant, id),
    CHECK ((game IS NULL) = (channel IS NULL)),
    CHECK (line IS NULL OR channel IS NOT NULL),
    FOREIGN KEY (tenant, room) REFERENCES rooms (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, room, game) REFERENCES room_games (tenant, room, game) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX room_messages_in_order ON room_messages (tenant, room, sequence);
CREATE INDEX room_messages_sent_at ON room_messages (tenant, sent_at);
CREATE INDEX room_messages_account ON room_messages (tenant, account) WHERE account IS NOT NULL;

ALTER TABLE room_messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE room_messages FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON room_messages
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

-- What someone wrote can be taken down, and never changed.
GRANT SELECT, INSERT, DELETE ON room_messages TO hushfire_server;
GRANT UPDATE (removed, account) ON room_messages TO hushfire_server;

-- Whether the Narrator has stopped them writing where other players read.
ALTER TABLE room_people ADD COLUMN muted boolean NOT NULL DEFAULT false;
