-- A moderator is 18 or over, because they read reports of abuse
-- (docs/adr/0054-the-team-in-the-console.md).

-- As 0024 made it, but `under-18` for making someone a moderator whose account isn't an adult's.
-- Replacing it keeps who may call it.
CREATE OR REPLACE FUNCTION change_team(actor uuid, who uuid, new_role text) RETURNS text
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
    IF new_role = 'moderator' AND NOT EXISTS (
        SELECT FROM accounts AS a WHERE a.tenant = here AND a.id = who AND a.age_band = '18+'
    ) THEN
        RETURN 'under-18';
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
