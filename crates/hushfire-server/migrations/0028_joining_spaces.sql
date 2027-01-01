-- What people are called in a space, and the links that let them in (docs/design/community.md section 2).

-- The secret in the link that lets people in, if there is one.
ALTER TABLE scopes
    ADD COLUMN invite text CHECK (length(invite) = 64),
    ADD CONSTRAINT scopes_invite UNIQUE (tenant, invite),
    ADD CONSTRAINT scopes_invite_kind CHECK (invite IS NULL OR kind = 'space');

ALTER TABLE scope_members
    -- How other members' apps refer to them. An account's own id would link someone across spaces.
    ADD COLUMN id uuid NOT NULL DEFAULT gen_random_uuid(),
    -- What they're called in the space, and in its groups.
    ADD COLUMN name text CHECK (length(name) BETWEEN 1 AND 80),
    -- The name as a reader sees it, so nobody can pass for someone else there.
    ADD COLUMN name_key text,
    ADD CONSTRAINT scope_members_id UNIQUE (tenant, id),
    ADD CONSTRAINT scope_members_name UNIQUE (tenant, scope, name_key),
    ADD CONSTRAINT scope_members_named CHECK (
        (kind = 'space') = (name IS NOT NULL) AND (name IS NULL) = (name_key IS NULL));

GRANT UPDATE (invite) ON scopes TO hushfire_server;
GRANT UPDATE (name, name_key) ON scope_members TO hushfire_server;
