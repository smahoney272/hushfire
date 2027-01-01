-- Blocking someone from a room, and undoing it from the account page (docs/adr/0047).

-- An id for the person who made it to undo it by, so the page is never told the other account's.
ALTER TABLE blocks ADD COLUMN id uuid NOT NULL DEFAULT gen_random_uuid();
ALTER TABLE blocks ADD CONSTRAINT blocks_id UNIQUE (tenant, id);

-- What the blocked person was called where it was done, so whoever did it knows which it is.
ALTER TABLE blocks ADD COLUMN known_as text NOT NULL DEFAULT '';
