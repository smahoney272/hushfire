-- Ages and audiences (safety.md section 2).
--
-- Everyone in a room gave their age before they joined. Only the band and how the age was given
-- are kept, never the month and year of birth, and they go with the room. Each room is for one
-- audience, chosen when it was opened.
--
-- Rooms opened before the age screen hold people whose age was never asked, and who couldn't be
-- let back in. Online rooms were for trying out until now (ADR 0021), so they're deleted.

DELETE FROM rooms;

ALTER TABLE rooms
    ADD COLUMN audience text NOT NULL
        CHECK (audience IN ('mixed', 'adults-only', 'teens-only'));

ALTER TABLE room_people
    ADD COLUMN age_band text NOT NULL CHECK (age_band IN ('13-15', '16-17', '18+')),
    -- How the age came to be known. Stronger checks than saying it come later.
    ADD COLUMN age_given text NOT NULL CHECK (age_given IN ('declared'));
