-- Game packs that aren't built in, each as the document it was compiled to, by its fingerprint
-- (docs/adr/0099-storing-packs.md). A document never changes: another version is another row.
CREATE TABLE packs (
    tenant       text        NOT NULL,
    -- `sha256:` and the hash of the document.
    fingerprint  text        NOT NULL,
    document     text        NOT NULL,
    -- Since when nothing has used it. It's deleted once no room that did could still be open.
    unused_since timestamptz DEFAULT now(),
    PRIMARY KEY (tenant, fingerprint),
    CHECK (fingerprint = 'sha256:' || encode(sha256(convert_to(document, 'UTF8')), 'hex'))
);

ALTER TABLE packs ENABLE ROW LEVEL SECURITY;
ALTER TABLE packs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON packs
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (unused_since) ON packs TO hushfire_server;

-- The packs an instance has, and which version of each its new games are played with.
CREATE TABLE installed_packs (
    tenant      text NOT NULL,
    -- The pack's own id, such as `werewolf`.
    pack        text NOT NULL,
    fingerprint text NOT NULL,
    PRIMARY KEY (tenant, pack),
    FOREIGN KEY (tenant, fingerprint) REFERENCES packs (tenant, fingerprint)
);

ALTER TABLE installed_packs ENABLE ROW LEVEL SECURITY;
ALTER TABLE installed_packs FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON installed_packs
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (fingerprint) ON installed_packs TO hushfire_server;
