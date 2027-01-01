-- Words people wrote in a game, such as the Narrator's notes (docs/adr/0025-free-text-in-prompts.md).
--
-- The log names them only by `id`, so they can be deleted on their own schedule: 30 days after they
-- were written (docs/design/engine.md, section 8), or with their game's room, whichever is first.

CREATE TABLE room_texts (
    room       text    NOT NULL,
    game       integer NOT NULL,
    -- The number the log names them by: random, so it says nothing about the game.
    id         bigint  NOT NULL,
    words      text    NOT NULL,
    -- Seconds since 1970, as the board gives it.
    written_at bigint  NOT NULL,
    -- The batch that wrote them.
    batch      bigint  NOT NULL,
    PRIMARY KEY (room, game, id),
    FOREIGN KEY (room, game) REFERENCES room_games (room, game) ON DELETE CASCADE
);

-- The sweep deletes by age.
CREATE INDEX room_texts_written_at ON room_texts (written_at);
