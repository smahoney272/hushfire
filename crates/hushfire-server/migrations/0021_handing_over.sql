-- Handing a case over to the police or a reporting centre (docs/design/safety.md section 5,
-- docs/adr/0052-handing-a-case-over.md).

-- What's known about an account: who it is, its ways in and where it's signed in. Times are ISO 8601,
-- in UTC, because people outside the instance read them.
CREATE FUNCTION account_details(of_tenant text, of_account uuid) RETURNS jsonb
LANGUAGE sql STABLE SET search_path = public, pg_temp AS $$
    SELECT jsonb_build_object(
        'id', a.id,
        'created', to_char(a.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'),
        'deletion_due', to_char(a.deletion_due AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'),
        'born', jsonb_build_object('year', a.born_year, 'month', a.born_month),
        'age_band', a.age_band,
        'age_given', a.age_given,
        'country', a.country,
        'sign_in_methods', (
            SELECT coalesce(jsonb_agg(jsonb_build_object(
                'kind', m.kind,
                'subject', m.subject,
                'name', coalesce(p.name, m.display),
                'added', to_char(m.added_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'),
                'last_used',
                    to_char(m.last_used_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
            ) ORDER BY m.added_at, m.id), '[]')
            FROM account_methods AS m
            LEFT JOIN passkeys AS p ON p.tenant = m.tenant AND p.method = m.id
            WHERE m.tenant = a.tenant AND m.account = a.id),
        'sessions', (
            SELECT coalesce(jsonb_agg(jsonb_build_object(
                'device', s.device,
                'place', s.place,
                'created', to_char(s.created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"'),
                'last_used',
                    to_char(s.last_used_at AT TIME ZONE 'UTC', 'YYYY-MM-DD"T"HH24:MI:SS"Z"')
            ) ORDER BY s.last_used_at DESC, s.id), '[]')
            FROM sessions AS s WHERE s.tenant = a.tenant AND s.account = a.id))
    FROM accounts AS a WHERE a.tenant = of_tenant AND a.id = of_account
$$;
REVOKE EXECUTE ON FUNCTION account_details(text, uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION account_details(text, uuid) TO hushfire_server;

-- The account a held case is about, as it was when the hold began, so deleting the account doesn't lose
-- it. It isn't a reference to the account, which may be gone. The server can only read it.
CREATE TABLE held_accounts (
    tenant  text        NOT NULL,
    report  uuid        NOT NULL,
    kept_at timestamptz NOT NULL DEFAULT now(),
    details jsonb       NOT NULL,
    PRIMARY KEY (tenant, report),
    FOREIGN KEY (tenant, report) REFERENCES reports (tenant, id) ON DELETE CASCADE
);

-- Keeps the account's details when a hold begins, and deletes them when it ends.
CREATE FUNCTION keep_held_account() RETURNS trigger
LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
BEGIN
    IF NEW.legal_hold THEN
        INSERT INTO held_accounts (tenant, report, details)
        SELECT NEW.tenant, NEW.id, d.details
        FROM account_details(NEW.tenant, NEW.subject) AS d (details)
        WHERE d.details IS NOT NULL
        ON CONFLICT DO NOTHING;
    ELSE
        DELETE FROM held_accounts WHERE tenant = NEW.tenant AND report = NEW.id;
    END IF;
    RETURN NULL;
END
$$;
REVOKE EXECUTE ON FUNCTION keep_held_account() FROM PUBLIC;
CREATE TRIGGER keep_held_account AFTER UPDATE OF legal_hold ON reports
    FOR EACH ROW EXECUTE FUNCTION keep_held_account();

-- Whom a case was reported to outside the instance.
CREATE TABLE referrals (
    tenant      text        NOT NULL,
    id          uuid        NOT NULL,
    report      uuid        NOT NULL,
    authority   text        NOT NULL CHECK (authority IN ('ncmec', 'nca', 'police', 'other')),
    -- What they call it. Nobody's name.
    reference   text        CHECK (length(reference) BETWEEN 1 AND 200),
    referred_at timestamptz NOT NULL,
    recorded_at timestamptz NOT NULL DEFAULT now(),
    recorded_by uuid,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, report) REFERENCES reports (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, recorded_by)
        REFERENCES accounts (tenant, id) ON DELETE SET NULL (recorded_by)
);
CREATE INDEX referrals_report ON referrals (tenant, report);
CREATE INDEX referrals_recorded_by ON referrals (tenant, recorded_by);

ALTER TABLE held_accounts ENABLE ROW LEVEL SECURITY;
ALTER TABLE held_accounts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON held_accounts
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
ALTER TABLE referrals ENABLE ROW LEVEL SECURITY;
ALTER TABLE referrals FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON referrals
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT ON held_accounts TO hushfire_server;
GRANT SELECT, INSERT ON referrals TO hushfire_server;
