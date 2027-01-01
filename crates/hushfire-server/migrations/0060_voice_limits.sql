-- Controls over a room's voice (docs/adr/0107-controls-over-voice.md): whether everyone holds a button to talk, what the
-- Narrator lets each person do in voice when it isn't everything, and who has come into voice, so moderators are
-- offered to mute only those who have.
ALTER TABLE rooms ADD COLUMN voice_hold boolean NOT NULL DEFAULT false;
ALTER TABLE room_people ADD COLUMN voice_may text CHECK (voice_may IN ('listen', 'nothing'));
ALTER TABLE room_people ADD COLUMN used_voice boolean NOT NULL DEFAULT false;
