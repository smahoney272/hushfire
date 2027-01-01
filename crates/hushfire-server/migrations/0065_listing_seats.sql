-- Seats in listed games, had and asked for (docs/adr/0116-joining-a-listed-game.md).
CREATE TABLE listing_seats (
    tenant   text        NOT NULL,
    id       uuid        NOT NULL DEFAULT gen_random_uuid(),
    listing  uuid        NOT NULL,
    account  uuid        NOT NULL,
    -- Asked for, had, or refused. One that was refused stays, so it can't be asked for again.
    state    text        NOT NULL CHECK (state IN ('asked', 'playing', 'refused')),
    -- What they're to be called there.
    called   text        NOT NULL,
    -- What they told whoever runs the game.
    note     text        NOT NULL DEFAULT '',
    asked_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, listing, account),
    FOREIGN KEY (tenant, listing) REFERENCES listings (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX listing_seats_account ON listing_seats (tenant, account);

ALTER TABLE listing_seats ENABLE ROW LEVEL SECURITY;
ALTER TABLE listing_seats FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON listing_seats
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (state, note) ON listing_seats TO hushfire_server;
