-- Who can reach someone, and who sees what they do (docs/adr/0136-who-sees-what.md). Nobody has a row until they choose.
CREATE TABLE reach (
    tenant   text NOT NULL,
    account  uuid NOT NULL,
    -- Who can write to them, and whom they can write to.
    messages text NOT NULL CHECK (messages IN ('everyone', 'members', 'friends', 'nobody')),
    -- Who can ask to be friends.
    requests text NOT NULL CHECK (requests IN ('everyone', 'members', 'nobody')),
    -- Who sees that they're in a game.
    status   text NOT NULL CHECK (status IN ('members', 'friends', 'nobody')),
    -- Who sees which friends they have in common.
    friends  text NOT NULL CHECK (friends IN ('members', 'friends', 'nobody')),
    PRIMARY KEY (tenant, account),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE reach ENABLE ROW LEVEL SECURITY;
ALTER TABLE reach FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON reach
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON reach TO hushfire_server;
GRANT UPDATE (messages, requests, status, friends) ON reach TO hushfire_server;
