-- The pictures of packs an operator installed for everyone (docs/adr/0109-pack-pictures.md). They go when their pack does.
CREATE TABLE pack_art (
    tenant      text  NOT NULL,
    fingerprint text  NOT NULL,
    -- Its name in the pack's art/, such as `seer.svg`.
    name        text  NOT NULL,
    media_type  text  NOT NULL CHECK (media_type IN ('image/svg+xml', 'image/png', 'image/webp', 'image/jpeg')),
    bytes       bytea NOT NULL,
    PRIMARY KEY (tenant, fingerprint, name),
    FOREIGN KEY (tenant, fingerprint) REFERENCES packs (tenant, fingerprint) ON DELETE CASCADE
);

ALTER TABLE pack_art ENABLE ROW LEVEL SECURITY;
ALTER TABLE pack_art FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON pack_art
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT ON pack_art TO hushfire_server;
