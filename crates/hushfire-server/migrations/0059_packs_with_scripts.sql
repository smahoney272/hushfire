-- Packs with scripts that spaces want for themselves (docs/adr/0105-scripts-calculate.md). An operator reads one and says yes, which
-- makes it the space's, or says why not. A version the space has already carries on meanwhile, so these are apart from
-- space_packs.
CREATE TABLE space_pack_requests (
    tenant          text        NOT NULL,
    scope           uuid        NOT NULL,
    -- Only a space has them, which this makes the reference check.
    scope_kind      text        NOT NULL GENERATED ALWAYS AS ('space') STORED,
    -- The pack's own id. Asking for another version takes this one's place.
    pack            text        NOT NULL,
    fingerprint     text        NOT NULL,
    asked_by        uuid,
    asked_at        timestamptz NOT NULL DEFAULT now(),
    -- What the operator said, if they wouldn't. Until then it's waiting.
    refused_because text        CHECK (length(refused_because) BETWEEN 1 AND 2000),
    PRIMARY KEY (tenant, scope, pack),
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE,
    FOREIGN KEY (tenant, fingerprint) REFERENCES packs (tenant, fingerprint),
    FOREIGN KEY (tenant, asked_by) REFERENCES accounts (tenant, id) ON DELETE SET NULL (asked_by)
);
CREATE INDEX space_pack_requests_waiting ON space_pack_requests (tenant, asked_at) WHERE refused_because IS NULL;
CREATE INDEX space_pack_requests_fingerprint ON space_pack_requests (tenant, fingerprint);
CREATE INDEX space_pack_requests_asked_by ON space_pack_requests (tenant, asked_by);

ALTER TABLE space_pack_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE space_pack_requests FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON space_pack_requests
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (fingerprint, asked_by, asked_at, refused_because) ON space_pack_requests TO hushfire_server;
