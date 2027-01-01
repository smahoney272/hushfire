-- Name and text checks, and names a moderator has someone change
-- (docs/adr/0048-name-and-text-checks.md).

-- Names, pronouns and other text a moderator said are fine, whatever a word list says. Kept as
-- they're compared, so one spelling allows only those that look the same.
CREATE TABLE allowed_names (
    tenant     text        NOT NULL,
    key        text        NOT NULL CHECK (length(key) BETWEEN 1 AND 200),
    allowed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, key)
);
ALTER TABLE allowed_names ENABLE ROW LEVEL SECURITY;
ALTER TABLE allowed_names FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON allowed_names
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, DELETE ON allowed_names TO hushfire_server;

-- A report can ask for a name the check refused. Its id is the name, as it's compared.
ALTER TABLE reports
    DROP CONSTRAINT reports_about_check,
    ADD CONSTRAINT reports_about_check CHECK (about IN (
        'person', 'message', 'voice', 'listing', 'space', 'group', 'pack', 'recap', 'described',
        'name'));
CREATE INDEX reports_names ON reports (tenant, about_id) WHERE about = 'name';

-- What someone was called when they were told to choose another name, to refuse it to them again,
-- and to give it back if that's undone.
ALTER TABLE moderation_actions
    ADD COLUMN called text CHECK (length(called) <= 100),
    ADD COLUMN called_pronouns text CHECK (length(called_pronouns) <= 100),
    ADD CONSTRAINT moderation_actions_called CHECK (
        (kind = 'force-rename') = (called IS NOT NULL)
        AND (called IS NOT NULL OR called_pronouns IS NULL));

-- The action that took someone's name, until they've chosen another. Meanwhile they go by a number.
ALTER TABLE room_people ADD COLUMN renamed_by uuid;
CREATE INDEX room_people_renamed ON room_people (tenant, renamed_by) WHERE renamed_by IS NOT NULL;
