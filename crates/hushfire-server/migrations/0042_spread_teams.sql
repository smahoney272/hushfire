-- Rooms that spread teams around (docs/adr/0084-spreading-teams-around.md): someone is a little less
-- likely to be on the team they were last on. The team is by its identifier in the game's pack, and it's
-- kept only in rooms that do this, once the game is over.
ALTER TABLE rooms ADD COLUMN spread_teams boolean NOT NULL DEFAULT false;
ALTER TABLE room_people ADD COLUMN last_team text;
ALTER TABLE room_people ADD COLUMN last_team_at timestamptz;
ALTER TABLE room_people ADD CONSTRAINT room_people_last_team CHECK ((last_team IS NULL) = (last_team_at IS NULL));
