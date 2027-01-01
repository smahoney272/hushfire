-- Spaces for people from 13 to 17, and the checks on the adults who run them
-- (docs/adr/0062-teens-only-spaces.md).

-- What an instance answers for before it offers them. No row means nothing is filled in.
CREATE TABLE safeguarding (
    tenant         text        PRIMARY KEY,
    lead           text        CHECK (length(lead) BETWEEN 1 AND 320),
    response_hours integer     CHECK (response_hours BETWEEN 1 AND 72),
    waived         boolean     NOT NULL DEFAULT false,
    changed_at     timestamptz NOT NULL DEFAULT now()
);

-- Adults an operator has recorded as checked, and when the check was done. The check itself isn't kept.
CREATE TABLE vetted (
    tenant      text        NOT NULL,
    account     uuid        NOT NULL,
    checked_on  date        NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, account),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE safeguarding ENABLE ROW LEVEL SECURITY;
ALTER TABLE safeguarding FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON safeguarding
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE vetted ENABLE ROW LEVEL SECURITY;
ALTER TABLE vetted FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON vetted
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, UPDATE ON safeguarding TO hushfire_server;
GRANT SELECT, INSERT, UPDATE, DELETE ON vetted TO hushfire_server;

-- Set when a space is made, and the same for its groups. The server can't change it.
ALTER TABLE scopes ADD COLUMN teens_only boolean NOT NULL DEFAULT false;
-- Whether it happened in one, which outlasts the space.
ALTER TABLE reports ADD COLUMN teens_only boolean NOT NULL DEFAULT false;

-- Whether an account is an adult's who may help run teens-only spaces, by the instance's setting and any
-- stricter one of the place's. A setting that can't be read counts as the strictest.
CREATE FUNCTION runs_teens_spaces(here text, who uuid, place uuid) RETURNS boolean
LANGUAGE sql STABLE SET search_path = public, pg_temp AS $$
    WITH asked (choice) AS (
        SELECT coalesce((
            SELECT coalesce(s.settings ->> 'teens_only_staff', 'vetted') FROM safety_settings AS s
            WHERE s.tenant = here ORDER BY s.version DESC LIMIT 1), 'vetted')
        UNION ALL
        SELECT coalesce((
            SELECT q.safety ->> 'teens_only_staff' FROM scope_settings AS q
            WHERE q.tenant = here AND q.scope = p.id ORDER BY q.version DESC LIMIT 1), 'any-adult')
        FROM scopes AS p
        WHERE p.tenant = here AND (p.id = place OR p.id = (
            SELECT g.parent FROM scopes AS g WHERE g.tenant = here AND g.id = place))
    ), rule (strictness) AS (
        SELECT max(coalesce(array_position(ARRAY['any-adult', 'vetted', 'vetted-team'], choice), 3))
        FROM asked
    )
    SELECT EXISTS (
               SELECT 1 FROM accounts AS a
               WHERE a.tenant = here AND a.id = who AND a.age_band = '18+')
       AND (EXISTS (SELECT 1 FROM vetted AS v WHERE v.tenant = here AND v.account = who)
            OR (r.strictness = 1
                AND EXISTS (SELECT 1 FROM safeguarding AS w WHERE w.tenant = here AND w.waived)))
       AND (r.strictness < 3 OR EXISTS (
               SELECT 1 FROM instance_team AS t
               WHERE t.tenant = here AND t.account = who AND t.role IN ('operator', 'moderator')))
    FROM rule AS r
$$;

-- Whether an account can handle cases from teens-only spaces. If nobody in the team is vetted, its operators
-- do, so a report is never left with nobody to read it.
CREATE FUNCTION handles_teens_cases(here text, who uuid, place uuid) RETURNS boolean
LANGUAGE sql STABLE SET search_path = public, pg_temp AS $$
    SELECT runs_teens_spaces(here, who, place)
        OR (EXISTS (SELECT 1 FROM instance_team AS t
                    WHERE t.tenant = here AND t.account = who AND t.role = 'operator')
            AND NOT EXISTS (
                SELECT 1 FROM instance_team AS t
                JOIN vetted AS v ON v.tenant = here AND v.account = t.account
                WHERE t.tenant = here AND t.role IN ('operator', 'moderator')))
$$;

REVOKE ALL ON FUNCTION runs_teens_spaces(text, uuid, uuid) FROM PUBLIC;
REVOKE ALL ON FUNCTION handles_teens_cases(text, uuid, uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION runs_teens_spaces(text, uuid, uuid) TO hushfire_server;
GRANT EXECUTE ON FUNCTION handles_teens_cases(text, uuid, uuid) TO hushfire_server;
