-- What people say in the games they list, kept to say again (docs/adr/0140-listing-templates.md).
CREATE TABLE listing_templates (
    tenant     text        NOT NULL,
    id         uuid        NOT NULL DEFAULT gen_random_uuid(),
    account    uuid        NOT NULL,
    -- The space it's shared in. Without one, only its owner sees it.
    scope      uuid,
    -- Only a space has them, which this makes the reference check.
    scope_kind text        NOT NULL GENERATED ALWAYS AS ('space') STORED,
    -- What its owner calls it. Keeping another in the same place with the same name replaces it.
    name       text        NOT NULL,
    says       jsonb       NOT NULL,
    -- How many weeks apart a game made from it is played, if it repeats.
    weeks      smallint    CHECK (weeks BETWEEN 1 AND 4),
    kept_at    timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, id),
    UNIQUE NULLS NOT DISTINCT (tenant, account, scope, name),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, scope, scope_kind) REFERENCES scopes (tenant, id, kind) ON DELETE CASCADE
);
CREATE INDEX listing_templates_scope ON listing_templates (tenant, scope);

ALTER TABLE listing_templates ENABLE ROW LEVEL SECURITY;
ALTER TABLE listing_templates FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON listing_templates
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE, UPDATE (says, weeks, kept_at) ON listing_templates TO hushfire_server;
