-- The account someone in a room has, once they make one or sign in to one there (ADR 0026). Their
-- device's key goes on working too. Nobody else in the room is told.

ALTER TABLE room_people
    ADD COLUMN account uuid,
    -- Deleting an account leaves the seat to the device that has its key.
    ADD CONSTRAINT room_people_account_fkey FOREIGN KEY (tenant, account)
        REFERENCES accounts (tenant, id) ON DELETE SET NULL (account);

-- An account is at most one person in a room. This also finds the rooms an account is in.
CREATE UNIQUE INDEX room_people_account ON room_people (tenant, account, room)
    WHERE account IS NOT NULL;
