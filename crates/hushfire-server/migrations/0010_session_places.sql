-- The rough place each session was last used from, such as "Leeds, United Kingdom", shown beside
-- it in the account's settings so its owner can spot one that isn't theirs (ADR 0026). It comes
-- from the instance's place database, if it has one. The address it was found from is never kept.

ALTER TABLE sessions
    ADD COLUMN place text CHECK (length(place) BETWEEN 1 AND 200);
