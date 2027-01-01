-- What a space's moderators write to a member as moderators, and what the member answers
-- (docs/adr/0141-writing-as-moderators.md). There's one thread for each member of a space.
CREATE TABLE team_threads (
    tenant       text        NOT NULL,
    id           uuid        NOT NULL DEFAULT gen_random_uuid(),
    scope        uuid        NOT NULL,
    -- Only a space has them, which this makes the reference check.
    scope_kind   text        NOT NULL GENERATED ALWAYS AS ('space') STORED,
    -- The member.
    account      uuid        NOT NULL,
    -- The last message the member has read, and the last any of the moderators has.
    read_to      bigint      NOT NULL DEFAULT 0,
    team_read_to bigint      NOT NULL DEFAULT 0,
    opened_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, scope, account),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX team_threads_account ON team_threads (tenant, account);

CREATE TABLE team_messages (
    tenant    text        NOT NULL,
    -- Random. The order they were sent in is never told to anyone.
    id        uuid        NOT NULL DEFAULT gen_random_uuid(),
    sequence  bigint      NOT NULL GENERATED ALWAYS AS IDENTITY,
    thread    uuid        NOT NULL,
    -- Who wrote it. The member is never told which moderator did.
    writer    uuid        NOT NULL,
    from_team boolean     NOT NULL,
    words     text        NOT NULL CHECK (length(words) BETWEEN 1 AND 500),
    sent_at   timestamptz NOT NULL DEFAULT now(),
    -- Whether its writer took it back. The words stay for whoever deals with a report.
    removed   boolean     NOT NULL DEFAULT false,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, thread) REFERENCES team_threads (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, writer) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX team_messages_in_order ON team_messages (tenant, thread, sequence);
CREATE INDEX team_messages_writer ON team_messages (tenant, writer, sent_at);

ALTER TABLE team_threads ENABLE ROW LEVEL SECURITY;
ALTER TABLE team_threads FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON team_threads
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (read_to, team_read_to) ON team_threads TO hushfire_server;

ALTER TABLE team_messages ENABLE ROW LEVEL SECURITY;
ALTER TABLE team_messages FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON team_messages
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (removed) ON team_messages TO hushfire_server;

-- News of a thread. Its title is the space for the member, and the member for a moderator.
ALTER TABLE news ADD COLUMN thread uuid;
ALTER TABLE news ADD FOREIGN KEY (tenant, thread) REFERENCES team_threads (tenant, id) ON DELETE CASCADE;
ALTER TABLE news ADD UNIQUE (tenant, account, thread, kind);
CREATE INDEX news_thread ON news (tenant, thread);
ALTER TABLE news DROP CONSTRAINT news_kind_check;
ALTER TABLE news DROP CONSTRAINT news_about_check;
ALTER TABLE news ADD CONSTRAINT news_kind_check CHECK (kind IN (
    'offered', 'invited', 'accepted', 'waitlisted', 'refused', 'missed', 'asked', 'check', 'soon', 'moved', 'removed',
    'listed', 'found', 'befriend', 'befriended', 'messaged', 'team-wrote', 'team-answered'));
ALTER TABLE news ADD CONSTRAINT news_about_check CHECK (CASE
    WHEN kind = 'removed' THEN
        listing IS NULL AND friend IS NULL AND thread IS NULL AND title IS NOT NULL AND starts_at IS NOT NULL
    WHEN kind IN ('befriend', 'befriended', 'messaged') THEN
        listing IS NULL AND friend IS NOT NULL AND thread IS NULL AND title IS NOT NULL AND starts_at IS NULL
    WHEN kind IN ('team-wrote', 'team-answered') THEN
        listing IS NULL AND friend IS NULL AND thread IS NOT NULL AND title IS NOT NULL AND starts_at IS NULL
    ELSE listing IS NOT NULL AND friend IS NULL AND thread IS NULL AND title IS NULL AND starts_at IS NULL END);
