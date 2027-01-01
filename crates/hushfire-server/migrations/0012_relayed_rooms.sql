-- Rooms that relay an in-person game run on the Narrator's own device (ADR 0037). The server holds
-- no game for them: it passes each seat's screen on, and keeps the board's backup, encrypted with
-- a key the server never sees.

ALTER TABLE rooms
    ADD COLUMN relayed      boolean NOT NULL DEFAULT false,
    -- SHA-256 of the proof that comes from the backup code. Whoever has it can restore the game.
    ADD COLUMN restore_hash bytea,
    -- The board's last backup, encrypted on the board. The server can't read it.
    ADD COLUMN backup       bytea,
    ADD COLUMN backup_at    timestamptz,
    ADD CONSTRAINT rooms_relayed_only CHECK (relayed OR (restore_hash IS NULL AND backup IS NULL)),
    ADD CONSTRAINT rooms_relayed_restore CHECK (NOT relayed OR restore_hash IS NOT NULL);
