-- Operators add and remove moderators and auditors in the console
-- (docs/adr/0054-the-team-in-the-console.md).

ALTER TABLE instance_team DROP CONSTRAINT instance_team_role_check;
ALTER TABLE instance_team ADD CONSTRAINT instance_team_role_check
    CHECK (role IN ('operator', 'moderator', 'auditor'));

-- Makes `who` a moderator or an auditor of the current tenant's instance for its operator `actor`, or
-- takes them out of the team with no role. Returns `done`, or why not. The server can't write to
-- `instance_team`, and after an instance is set up this is the only way round that. It never makes,
-- changes or removes an operator, and it writes the audit log itself, so whoever takes over the server
-- can't make an operator, or anyone else without a trace.
CREATE FUNCTION change_team(actor uuid, who uuid, new_role text) RETURNS text
LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    here text := current_setting('hushfire.tenant', true);
    old_role text;
BEGIN
    IF new_role NOT IN ('moderator', 'auditor') THEN
        RAISE EXCEPTION 'only a moderator or an auditor can be made here';
    END IF;
    -- One change at a time, so each entry in the log says what was there before.
    PERFORM pg_advisory_xact_lock(hashtextextended('hushfire.instance-team:' || here, 0));
    IF NOT EXISTS (
        SELECT FROM instance_team AS t
        WHERE t.tenant = here AND t.account = actor AND t.role = 'operator'
    ) THEN
        RETURN 'not-allowed';
    END IF;
    IF NOT EXISTS (SELECT FROM accounts AS a WHERE a.tenant = here AND a.id = who) THEN
        RETURN 'no-account';
    END IF;
    SELECT t.role INTO old_role FROM instance_team AS t WHERE t.tenant = here AND t.account = who;
    IF old_role = 'operator' THEN
        RETURN 'operator';
    END IF;
    IF old_role IS NOT DISTINCT FROM new_role THEN
        RETURN 'done';
    END IF;
    -- The `team` command takes no lock, so each of these checks again that it isn't an operator's.
    IF new_role IS NULL THEN
        DELETE FROM instance_team AS t
        WHERE t.tenant = here AND t.account = who AND t.role <> 'operator';
    ELSE
        INSERT INTO instance_team AS t (tenant, account, role) VALUES (here, who, new_role)
        ON CONFLICT (tenant, account) DO UPDATE SET role = EXCLUDED.role
            WHERE t.tenant = here AND t.role <> 'operator';
    END IF;
    IF NOT FOUND THEN
        RETURN 'operator';
    END IF;
    INSERT INTO audit_log (tenant, level, actor_kind, actor, actor_role, action, target, before,
                           after)
    VALUES (here, 'instance', 'account', actor, 'operator', 'team-changed', who,
            CASE WHEN old_role IS NOT NULL THEN jsonb_build_object('role', old_role) END,
            CASE WHEN new_role IS NOT NULL THEN jsonb_build_object('role', new_role) END);
    RETURN 'done';
END
$$;
REVOKE ALL ON FUNCTION change_team(uuid, uuid, text) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION change_team(uuid, uuid, text) TO hushfire_server;
