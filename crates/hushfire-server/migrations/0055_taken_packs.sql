-- Packs moderators took down (docs/adr/0100-installing-packs.md), which can't be added again unless that's undone.
CREATE TABLE taken_packs (
    tenant      text NOT NULL,
    fingerprint text NOT NULL,
    action      uuid NOT NULL,
    PRIMARY KEY (tenant, fingerprint, action),
    FOREIGN KEY (tenant, action) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE
);

ALTER TABLE taken_packs ENABLE ROW LEVEL SECURITY;
ALTER TABLE taken_packs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON taken_packs
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON taken_packs TO hushfire_server;

-- Who added this version for the space, so a report about it is about them too.
ALTER TABLE space_packs
    ADD COLUMN added_by uuid,
    ADD FOREIGN KEY (tenant, added_by) REFERENCES accounts (tenant, id) ON DELETE SET NULL (added_by);
CREATE INDEX space_packs_added_by ON space_packs (tenant, added_by);
GRANT UPDATE (added_by) ON space_packs TO hushfire_server;
