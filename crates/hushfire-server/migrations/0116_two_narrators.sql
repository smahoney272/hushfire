-- Which of the two Narrators someone is, 1 or 2, in games that have two
-- (docs/adr/0184-two-people-as-the-two-narrators.md).
ALTER TABLE room_people ADD COLUMN narrates_as smallint CHECK (narrates_as IN (1, 2));
