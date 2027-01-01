-- People can watch a room from a link of its own (docs/adr/0096-watching-a-room.md). `watch` is the end of that link. It's
-- another one from the invite link's, and is there only while whoever runs the room has it on.
ALTER TABLE rooms ADD COLUMN watch text;
CREATE UNIQUE INDEX rooms_watch ON rooms (tenant, watch) WHERE watch IS NOT NULL;

-- Whether someone watches. Whoever does never runs the game or holds a seat.
ALTER TABLE room_people ADD COLUMN watches boolean NOT NULL DEFAULT false;
ALTER TABLE room_people ADD CONSTRAINT watchers_only_watch
    CHECK (NOT (watches AND (narrator OR co_narrator OR seat IS NOT NULL)));
