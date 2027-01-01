-- Setups people keep to play again (docs/adr/0103-keeping-setups.md): a game, its modifiers and what's changed of its setup.
-- They name the game and never a version of its pack, so whether one can still be played is worked out when it's used.
CREATE TABLE account_setups (
    tenant    text        NOT NULL,
    account   uuid        NOT NULL,
    -- What its owner calls it. Keeping another with the same name replaces it.
    name      text        NOT NULL,
    -- The game's id, such as `werewolf`.
    game      text        NOT NULL,
    modifiers text[]      NOT NULL,
    changes   jsonb       NOT NULL,
    kept_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, account, name),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE account_setups ENABLE ROW LEVEL SECURITY;
ALTER TABLE account_setups FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON account_setups
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE ON account_setups TO hushfire_server;

-- Those shared in a space, for whoever runs games there or in its groups.
CREATE TABLE space_setups (
    tenant     text NOT NULL,
    scope      uuid NOT NULL,
    -- Only a space has them, which this makes the reference check.
    scope_kind text NOT NULL GENERATED ALWAYS AS ('space') STORED,
    name       text NOT NULL,
    game       text NOT NULL,
    modifiers  text[] NOT NULL,
    changes    jsonb NOT NULL,
    shared_by  uuid,
    PRIMARY KEY (tenant, scope, name),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE,
    FOREIGN KEY (tenant, shared_by) REFERENCES accounts (tenant, id) ON DELETE SET NULL (shared_by)
);
CREATE INDEX space_setups_shared_by ON space_setups (tenant, shared_by);

ALTER TABLE space_setups ENABLE ROW LEVEL SECURITY;
ALTER TABLE space_setups FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON space_setups
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (game, modifiers, changes) ON space_setups TO hushfire_server;
