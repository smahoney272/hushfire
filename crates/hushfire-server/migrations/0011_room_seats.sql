-- The seat each person holds in the game being played, so that seats can join, leave and move
-- mid-game without renumbering anyone (ADR 0035). It's empty for the Narrator, in the lobby, and
-- for anyone waiting to be seated.

ALTER TABLE room_people
    ADD COLUMN seat integer CHECK (seat >= 0);

-- No two people in a room hold the same seat.
CREATE UNIQUE INDEX room_people_seat ON room_people (tenant, room, seat) WHERE seat IS NOT NULL;

-- Rooms already playing were seated in the order their players sit. Every tenant's rows are
-- given seats here, so row-level security is lifted for the tables' owner while it's done.
ALTER TABLE rooms NO FORCE ROW LEVEL SECURITY;
ALTER TABLE room_people NO FORCE ROW LEVEL SECURITY;
UPDATE room_people AS p SET seat = s.seat
FROM (
    SELECT p.tenant, p.room, p.person,
           row_number() OVER (PARTITION BY p.tenant, p.room ORDER BY p.place, p.person) - 1 AS seat
    FROM room_people AS p
    JOIN rooms AS r ON r.tenant = p.tenant AND r.id = p.room
    WHERE r.game IS NOT NULL AND NOT p.narrator
) AS s
WHERE p.tenant = s.tenant AND p.room = s.room AND p.person = s.person;
ALTER TABLE room_people FORCE ROW LEVEL SECURITY;
ALTER TABLE rooms FORCE ROW LEVEL SECURITY;
