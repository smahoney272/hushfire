-- Which game a room plays (docs/design/instances.md: enabled games).
--
-- The Narrator picks it from the games the instance offers when they open the room, and it can't
-- be changed afterwards. Rooms opened before there was a choice played Folk Werewolf.

ALTER TABLE rooms
    ADD COLUMN plays text NOT NULL DEFAULT 'werewolf';
