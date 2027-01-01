-- Waiting for a seat in a listed game that's full (docs/adr/0116-joining-a-listed-game.md).

-- Waiting for a seat, offered one that came free, and an offer that ran out join asked for, had and refused.
ALTER TABLE listing_seats DROP CONSTRAINT listing_seats_state_check;
ALTER TABLE listing_seats ADD CONSTRAINT listing_seats_state_check
    CHECK (state IN ('asked', 'playing', 'refused', 'waiting', 'offered', 'missed'));

-- When they went on the waitlist, which is what puts it in order.
ALTER TABLE listing_seats ADD COLUMN waits_from timestamptz;
-- How long the seat they're offered is kept for them.
ALTER TABLE listing_seats ADD COLUMN offered_until timestamptz;
ALTER TABLE listing_seats ADD CONSTRAINT listing_seats_line_check
    CHECK ((state <> 'waiting' OR waits_from IS NOT NULL) AND (state <> 'offered' OR offered_until IS NOT NULL));

GRANT UPDATE (waits_from, offered_until) ON listing_seats TO hushfire_server;
