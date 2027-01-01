-- What people who run games in a space say about themselves there (docs/adr/0137-pages-for-hosts.md). It goes when they
-- leave the space.
CREATE TABLE hosts (
    tenant    text   NOT NULL,
    id        uuid   NOT NULL DEFAULT gen_random_uuid(),
    scope     uuid   NOT NULL,
    account   uuid   NOT NULL,
    about     text   NOT NULL CHECK (length(about) <= 500),
    links     text[] NOT NULL CHECK (cardinality(links) <= 3),
    -- The action that hid it, until they write something else.
    hidden_by uuid,
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, scope, account),
    FOREIGN KEY (tenant, scope, account) REFERENCES scope_members (tenant, scope, account) ON DELETE CASCADE,
    FOREIGN KEY (tenant, hidden_by) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE
);
CREATE INDEX hosts_account ON hosts (tenant, account);
CREATE INDEX hosts_hidden_by ON hosts (tenant, hidden_by) WHERE hidden_by IS NOT NULL;

ALTER TABLE hosts ENABLE ROW LEVEL SECURITY;
ALTER TABLE hosts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON hosts
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON hosts TO hushfire_server;
GRANT UPDATE (about, links, hidden_by) ON hosts TO hushfire_server;

ALTER TABLE moderation_actions
    DROP CONSTRAINT moderation_actions_kind_check,
    ADD CONSTRAINT moderation_actions_kind_check CHECK (kind IN (
        'note', 'warning', 'mute-chat', 'mute-voice', 'remove-voice', 'remove-from-game', 'ban',
        'protective-hold', 'remove-message', 'hide-listing', 'hide-host', 'unpublish-pack', 'force-rename',
        'lock-room', 'remove-photo')),
    DROP CONSTRAINT moderation_actions_content,
    ADD CONSTRAINT moderation_actions_content CHECK (
        (kind IN ('remove-message', 'hide-listing', 'hide-host', 'unpublish-pack')) = (content IS NOT NULL));
