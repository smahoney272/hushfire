-- Who came to the listed games they had a seat in, who gave it up late and who didn't come
-- (docs/adr/0127-reliability-record.md).

ALTER TABLE listing_seats
    -- When they first came to the game's room, whether or not they were let in.
    ADD COLUMN came_at  timestamptz,
    -- What whoever runs the game said of someone who didn't come: that it isn't to count, or that they didn't, which
    -- only they can say of a game in person.
    ADD COLUMN absence  text CHECK (absence IN ('excused', 'noted')),
    -- When whoever runs the game gave it to them, if they'd asked. They may not have seen it in time.
    ADD COLUMN given_at timestamptz;
GRANT UPDATE (came_at, absence, given_at) ON listing_seats TO hushfire_server;

-- One for each game, written once it's over or they gave up their seat, and kept for six months.
CREATE TABLE game_records (
    tenant    text        NOT NULL,
    account   uuid        NOT NULL,
    -- The listing goes a day after its game starts, so this isn't a foreign key.
    listing   uuid        NOT NULL,
    -- Which game it was. What the listing said isn't kept.
    game      text        NOT NULL,
    starts_at timestamptz NOT NULL,
    became    text        NOT NULL CHECK (became IN ('came', 'gave-up', 'absent')),
    PRIMARY KEY (tenant, account, listing),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE game_records ENABLE ROW LEVEL SECURITY;
ALTER TABLE game_records FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON game_records
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (became, starts_at) ON game_records TO hushfire_server;
