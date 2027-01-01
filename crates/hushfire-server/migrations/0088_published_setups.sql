-- Setups published for everyone here (docs/adr/0142-publishing-setups.md). Nobody is told who published one.
CREATE TABLE published_setups (
    tenant    text        NOT NULL,
    id        uuid        NOT NULL DEFAULT gen_random_uuid(),
    -- Who published it, if they still have an account. It stays when they go.
    account   uuid,
    name      text        NOT NULL,
    game      text        NOT NULL,
    modifiers text[]      NOT NULL,
    changes   jsonb       NOT NULL,
    -- The SHA-256 of what's played, in hexadecimal, so that the same setup is there once.
    played    text        NOT NULL,
    made_at   timestamptz NOT NULL DEFAULT now(),
    -- The action that hid it.
    hidden_by uuid,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE SET NULL (account),
    FOREIGN KEY (tenant, hidden_by) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE
);
CREATE UNIQUE INDEX published_setups_played ON published_setups (tenant, played) WHERE hidden_by IS NULL;
CREATE INDEX published_setups_account ON published_setups (tenant, account);
CREATE INDEX published_setups_hidden_by ON published_setups (tenant, hidden_by) WHERE hidden_by IS NOT NULL;

ALTER TABLE published_setups ENABLE ROW LEVEL SECURITY;
ALTER TABLE published_setups FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON published_setups
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (hidden_by) ON published_setups TO hushfire_server;

ALTER TABLE moderation_actions
    DROP CONSTRAINT moderation_actions_kind_check,
    ADD CONSTRAINT moderation_actions_kind_check CHECK (kind IN (
        'note', 'warning', 'mute-chat', 'mute-voice', 'remove-voice', 'remove-from-game', 'ban',
        'protective-hold', 'remove-message', 'hide-listing', 'hide-host', 'hide-setup', 'unpublish-pack',
        'force-rename', 'lock-room', 'remove-photo')),
    DROP CONSTRAINT moderation_actions_content,
    ADD CONSTRAINT moderation_actions_content CHECK (
        (kind IN ('remove-message', 'hide-listing', 'hide-host', 'hide-setup', 'unpublish-pack'))
            = (content IS NOT NULL));
