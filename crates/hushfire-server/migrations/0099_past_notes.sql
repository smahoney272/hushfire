-- What a Narrator wrote about a game they ran, for whoever can look back on it (docs/adr/0156-sharing-a-recap.md).
CREATE TABLE past_notes (
    tenant     text        NOT NULL,
    id         uuid        NOT NULL DEFAULT gen_random_uuid(),
    past       uuid        NOT NULL,
    account    uuid        NOT NULL,
    words      text        NOT NULL,
    written_at timestamptz NOT NULL DEFAULT now(),
    -- The action that hid it.
    hidden_by  uuid,
    PRIMARY KEY (tenant, id),
    UNIQUE (tenant, past, account),
    -- It goes when the game can't be looked back on any more.
    FOREIGN KEY (tenant, past) REFERENCES past_logs (tenant, past) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, hidden_by) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE
);
CREATE INDEX past_notes_account ON past_notes (tenant, account);
CREATE INDEX past_notes_hidden_by ON past_notes (tenant, hidden_by) WHERE hidden_by IS NOT NULL;
ALTER TABLE past_notes ENABLE ROW LEVEL SECURITY;
ALTER TABLE past_notes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON past_notes
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE, UPDATE (words, written_at, hidden_by) ON past_notes TO hushfire_server;
