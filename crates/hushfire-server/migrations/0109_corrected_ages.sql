-- Correcting an age (docs/adr/0174-correcting-an-age.md).

-- An older age someone says is theirs, until a moderator agrees or doesn't. Each account has one at most.
CREATE TABLE age_requests (
    tenant     text        NOT NULL,
    account    uuid        NOT NULL,
    born_year  smallint    NOT NULL,
    born_month smallint    NOT NULL CHECK (born_month BETWEEN 1 AND 12),
    asked_at   timestamptz NOT NULL DEFAULT now(),
    -- Why a moderator didn't agree, kept until they ask again so that their account can say so.
    refused    text        CHECK (length(refused) BETWEEN 1 AND 4000),
    PRIMARY KEY (tenant, account),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE age_requests ENABLE ROW LEVEL SECURITY;
ALTER TABLE age_requests FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON age_requests
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
GRANT SELECT, INSERT, UPDATE, DELETE ON age_requests TO hushfire_server;

-- Takes a moderator who turns out to be under 18 out of the team. The server can't change the team itself, and this
-- does nothing to anyone whose account is an adult's, or to an operator.
CREATE FUNCTION underage_leaves_team(who uuid) RETURNS boolean
LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    here text := current_setting('hushfire.tenant', true);
BEGIN
    PERFORM pg_advisory_xact_lock(hashtextextended('hushfire.instance-team:' || here, 0));
    DELETE FROM instance_team AS t
    WHERE t.tenant = here AND t.account = who AND t.role = 'moderator' AND EXISTS (
        SELECT FROM accounts AS a WHERE a.tenant = here AND a.id = who AND a.age_band <> '18+');
    IF NOT FOUND THEN
        RETURN false;
    END IF;
    INSERT INTO audit_log (tenant, level, actor_kind, action, target, before)
    VALUES (here, 'instance', 'system', 'team-changed', who, jsonb_build_object('role', 'moderator'));
    RETURN true;
END
$$;
REVOKE ALL ON FUNCTION underage_leaves_team(uuid) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION underage_leaves_team(uuid) TO hushfire_server;
