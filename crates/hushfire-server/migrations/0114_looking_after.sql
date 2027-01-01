-- A role that lets someone learn to run games, beside someone who can (docs/adr/0181-looking-after-a-space.md).
ALTER TABLE custom_roles DROP CONSTRAINT custom_roles_can_check;
ALTER TABLE custom_roles ADD CONSTRAINT custom_roles_can_check CHECK (can <@ ARRAY[
    'run-games', 'run-beside', 'moderate', 'manage-members', 'change-settings', 'add-groups', 'add-packs', 'read-log']);

-- What a space's moderators note about a member, for each other. The member is never shown one.
CREATE TABLE member_notes (
    tenant     text        NOT NULL,
    id         uuid        NOT NULL DEFAULT gen_random_uuid(),
    scope      uuid        NOT NULL,
    -- Only a space has them, which this makes the reference check.
    scope_kind text        NOT NULL GENERATED ALWAYS AS ('space') STORED,
    -- The member. It stays if they leave, for if they come back.
    about      uuid        NOT NULL,
    writer     uuid        NOT NULL,
    words      text        NOT NULL CHECK (length(words) BETWEEN 1 AND 500),
    written_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    CHECK (about <> writer),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE,
    FOREIGN KEY (tenant, about) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, writer) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX member_notes_about ON member_notes (tenant, about, scope);
CREATE INDEX member_notes_writer ON member_notes (tenant, writer);
ALTER TABLE member_notes ENABLE ROW LEVEL SECURITY;
ALTER TABLE member_notes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON member_notes
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON member_notes TO hushfire_server;
