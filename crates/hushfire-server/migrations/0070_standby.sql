-- Standing by for a listed game: coming at the start in case someone who has a seat doesn't
-- (docs/adr/0116-joining-a-listed-game.md).

-- Only someone on the waitlist can, or who's offered a seat from it.
ALTER TABLE listing_seats ADD COLUMN standby boolean NOT NULL DEFAULT false;
ALTER TABLE listing_seats ADD CONSTRAINT listing_seats_standby_check
    CHECK (NOT standby OR state IN ('waiting', 'offered'));
GRANT UPDATE (standby) ON listing_seats TO hushfire_server;

-- Whether someone in a listed game's room is only standing by there. They aren't dealt in until they're given a seat.
ALTER TABLE room_people ADD COLUMN stands_by boolean NOT NULL DEFAULT false;
