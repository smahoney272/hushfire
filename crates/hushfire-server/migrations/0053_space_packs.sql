-- Packs a space has added for itself and its groups (docs/adr/0100-installing-packs.md), and which version of each its
-- new games are played with.
CREATE TABLE space_packs (
    tenant      text NOT NULL,
    scope       uuid NOT NULL,
    -- Only a space has them, which this makes the reference check.
    scope_kind  text NOT NULL GENERATED ALWAYS AS ('space') STORED,
    -- The pack's own id, such as `werewolf`.
    pack        text NOT NULL,
    fingerprint text NOT NULL,
    PRIMARY KEY (tenant, scope, pack),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE,
    FOREIGN KEY (tenant, fingerprint) REFERENCES packs (tenant, fingerprint)
);
CREATE INDEX space_packs_fingerprint ON space_packs (tenant, fingerprint);

ALTER TABLE space_packs ENABLE ROW LEVEL SECURITY;
ALTER TABLE space_packs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON space_packs
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (fingerprint) ON space_packs TO hushfire_server;

-- A space's own roles can add packs.
ALTER TABLE custom_roles DROP CONSTRAINT custom_roles_can_check;
ALTER TABLE custom_roles ADD CONSTRAINT custom_roles_can_check CHECK (can <@ ARRAY[
    'run-games', 'moderate', 'manage-members', 'change-settings', 'add-groups', 'add-packs', 'read-log']);
