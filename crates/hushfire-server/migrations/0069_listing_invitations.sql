-- Inviting people to a listed game, by name or by a link (docs/adr/0116-joining-a-listed-game.md).

-- The secret in its link, if it has one. Whoever runs the game can look at it again, as a space's can be.
ALTER TABLE listings ADD COLUMN invite text CHECK (length(invite) = 64);
GRANT UPDATE (invite) ON listings TO hushfire_server;

-- Invited, and turned that down, join what a seat can be.
ALTER TABLE listing_seats DROP CONSTRAINT listing_seats_state_check;
ALTER TABLE listing_seats ADD CONSTRAINT listing_seats_state_check
    CHECK (state IN ('asked', 'playing', 'refused', 'waiting', 'offered', 'missed', 'invited', 'declined'));
