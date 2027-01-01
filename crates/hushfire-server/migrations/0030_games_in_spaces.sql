-- Where each room is in the scope chain (docs/adr/0055-spaces-and-groups-in-the-database.md): a space, a
-- group, or the personal space of whoever opened it. A guest has none, so theirs has no place either.

ALTER TABLE rooms
    ADD COLUMN scope uuid,
    -- Deleting an account doesn't end a game other people are in. Deleting a space or a group deletes its
    -- rooms first, in the server's code, which has to tell the people in them.
    ADD CONSTRAINT rooms_scope FOREIGN KEY (tenant, scope) REFERENCES scopes (tenant, id)
        ON DELETE SET NULL (scope);
CREATE INDEX rooms_scope_index ON rooms (tenant, scope) WHERE scope IS NOT NULL;
