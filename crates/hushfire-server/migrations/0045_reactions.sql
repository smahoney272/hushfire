-- What people have marked each other's messages with (docs/adr/0088-reactions.md). They go with the message.
CREATE TABLE room_reactions (
    tenant   text    NOT NULL,
    message  uuid    NOT NULL,
    -- Who, by their number in the room.
    person   integer NOT NULL,
    reaction text    NOT NULL CHECK (reaction IN ('agree', 'disagree', 'laugh', 'surprise', 'suspect', 'love')),
    -- Whether the message's readers aren't told who it was.
    unnamed  boolean NOT NULL DEFAULT false,
    PRIMARY KEY (tenant, message, person, reaction),
    FOREIGN KEY (tenant, message) REFERENCES room_messages (tenant, id) ON DELETE CASCADE
);
ALTER TABLE room_reactions ENABLE ROW LEVEL SECURITY;
ALTER TABLE room_reactions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON room_reactions
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON room_reactions TO hushfire_server;
