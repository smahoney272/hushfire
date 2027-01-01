-- Rooms joined by invite link, and the games played in them.
--
-- A room and everything in it is deleted together, some days after it was last used. The log
-- refers to seats and never to people (ADR 0014), so deleting room_people leaves nobody's name.

CREATE TABLE rooms (
    -- Random, and what an invite link carries.
    id         text        PRIMARY KEY,
    -- Which tenant of the instance it belongs to. There's one until spaces exist.
    tenant     text        NOT NULL DEFAULT 'main',
    -- The game being played, or NULL in the lobby.
    game       integer,
    created_at timestamptz NOT NULL DEFAULT now(),
    active_at  timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX rooms_active_at ON rooms (active_at);

CREATE TABLE room_people (
    room     text    NOT NULL REFERENCES rooms (id) ON DELETE CASCADE,
    person   integer NOT NULL,
    -- SHA-256 of the key their device holds. The key itself is never stored.
    key_hash bytea   NOT NULL,
    name     text    NOT NULL,
    pronouns text,
    narrator boolean NOT NULL,
    -- Their place round the table. Seats are numbered in this order when a game starts.
    place    integer NOT NULL,
    PRIMARY KEY (room, person)
);

CREATE TABLE room_games (
    room       text        NOT NULL REFERENCES rooms (id) ON DELETE CASCADE,
    game       integer     NOT NULL,
    -- The pack, the setup and the random seed, as the board writes them. Secret while it's played.
    header     text        NOT NULL,
    started_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (room, game)
);

-- The game log, one row for each accepted batch. The primary key also stops two servers from both
-- running a game: the second to write a batch fails, and reloads the room.
CREATE TABLE room_batches (
    room        text    NOT NULL,
    game        integer NOT NULL,
    batch       bigint  NOT NULL,
    body        text    NOT NULL,
    -- Seconds since 1970. When deadlines end follows from these.
    accepted_at bigint  NOT NULL,
    PRIMARY KEY (room, game, batch),
    FOREIGN KEY (room, game) REFERENCES room_games (room, game) ON DELETE CASCADE
);
