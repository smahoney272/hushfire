-- How people get into a group (docs/design/community.md section 2).

ALTER TABLE scopes
    -- `open` lets in anyone who's in its space, who can see that it's there. `by-link` takes the link, and
    -- is all a space has.
    ADD COLUMN joining text NOT NULL DEFAULT 'by-link' CHECK (joining IN ('open', 'by-link')),
    ADD CONSTRAINT scopes_joining_kind CHECK (joining = 'by-link' OR kind = 'group'),
    DROP CONSTRAINT scopes_invite_kind,
    ADD CONSTRAINT scopes_invite_kind CHECK (
        invite IS NULL OR (kind IN ('space', 'group') AND joining = 'by-link'));

GRANT UPDATE (joining) ON scopes TO hushfire_server;
