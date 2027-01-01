-- Fingerprints and retention for the audit log (docs/adr/0044-a-chained-audit-log.md).
--
-- Each entry has a `digest` of what it says, and a `fingerprint` of that, its number, its time and
-- the fingerprint before it. Changing or removing an entry breaks every fingerprint after it.
-- Postgres works them out as an entry is added, so no caller can leave one out or choose it. The
-- server works them out again for itself when it checks the log (moderation/audit.rs), so the two
-- have to agree on every byte: a test fails if they don't.
--
-- An entry past its time is cleared: what it says goes, with the salt that kept the digest from
-- being guessed at, and its fingerprints stay, so the rest can still be checked.

-- What an entry says, digested.
CREATE FUNCTION audit_digest(e audit_log, salt bytea) RETURNS bytea
LANGUAGE sql STABLE SET search_path = public, pg_temp AS $$
    SELECT sha256(salt || convert_to(jsonb_build_array(
        e.tenant, e.level, e.scope, e.actor_kind, e.actor, e.actor_person, e.actor_role, e.action,
        e.target, e.target_person, e.target_thing, e.before, e.after, e.reason, e.report
    )::text, 'UTF8'))
$$;

-- An entry's fingerprint. The first of a tenant's follows nothing: `''`.
CREATE FUNCTION audit_fingerprint(previous bytea, digest bytea, entry bigint, at timestamptz)
RETURNS bytea LANGUAGE sql STABLE SET search_path = public, pg_temp AS $$
    SELECT sha256(previous || digest || convert_to(
        entry || ':' || (extract(epoch FROM at) * 1000000)::bigint, 'UTF8'))
$$;

-- What's left of a cleared entry.
CREATE TABLE audit_log_cleared (
    tenant      text        NOT NULL,
    entry       bigint      NOT NULL,
    at          timestamptz NOT NULL,
    digest      bytea       NOT NULL,
    fingerprint bytea       NOT NULL,
    cleared_at  timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, entry)
);

ALTER TABLE audit_log_cleared ENABLE ROW LEVEL SECURITY;
ALTER TABLE audit_log_cleared FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON audit_log_cleared
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

-- Auditors read the log and change nothing. Their reading is in it.
ALTER TABLE audit_log DROP CONSTRAINT audit_log_actor_role_check;
ALTER TABLE audit_log ADD CONSTRAINT audit_log_actor_role_check
    CHECK (actor_role IN ('narrator', 'moderator', 'admin', 'operator', 'auditor'));

-- Numbers now count up within a tenant, in the order of the chain. Those already given stay.
ALTER TABLE audit_log
    ALTER COLUMN entry DROP IDENTITY,
    ADD COLUMN salt bytea,
    ADD COLUMN digest bytea,
    ADD COLUMN fingerprint bytea;

-- The entries already there. The owner sees every tenant's while the policy isn't forced on it.
ALTER TABLE audit_log NO FORCE ROW LEVEL SECURITY;
DO $$
DECLARE
    e audit_log;
    of_tenant text;
    previous bytea;
BEGIN
    FOR e IN SELECT * FROM audit_log ORDER BY tenant, entry LOOP
        IF e.tenant IS DISTINCT FROM of_tenant THEN
            of_tenant := e.tenant;
            previous := '';
        END IF;
        e.salt := uuid_send(gen_random_uuid());
        e.digest := audit_digest(e, e.salt);
        previous := audit_fingerprint(previous, e.digest, e.entry, e.at);
        UPDATE audit_log SET salt = e.salt, digest = e.digest, fingerprint = previous
        WHERE tenant = e.tenant AND entry = e.entry;
    END LOOP;
END
$$;
ALTER TABLE audit_log FORCE ROW LEVEL SECURITY;
ALTER TABLE audit_log
    ALTER COLUMN salt SET NOT NULL,
    ALTER COLUMN digest SET NOT NULL,
    ALTER COLUMN fingerprint SET NOT NULL;

CREATE FUNCTION chain_audit_entry() RETURNS trigger
LANGUAGE plpgsql SET search_path = public, pg_temp AS $$
DECLARE
    last record;
BEGIN
    -- One entry at a time for each tenant, until its transaction ends, so none follows an entry
    -- that is then rolled back.
    PERFORM pg_advisory_xact_lock(hashtextextended('hushfire.audit_log:' || NEW.tenant, 0));
    SELECT entry, fingerprint INTO last FROM (
        SELECT entry, fingerprint FROM audit_log WHERE tenant = NEW.tenant
        UNION ALL
        SELECT entry, fingerprint FROM audit_log_cleared WHERE tenant = NEW.tenant
    ) AS entries ORDER BY entry DESC LIMIT 1;
    NEW.entry := coalesce(last.entry, 0) + 1;
    NEW.salt := uuid_send(gen_random_uuid());
    NEW.digest := audit_digest(NEW, NEW.salt);
    NEW.fingerprint :=
        audit_fingerprint(coalesce(last.fingerprint, ''), NEW.digest, NEW.entry, NEW.at);
    RETURN NEW;
END
$$;
CREATE TRIGGER chain BEFORE INSERT ON audit_log
    FOR EACH ROW EXECUTE FUNCTION chain_audit_entry();

-- Clears the current tenant's entries older than `keep_days`, and returns how many. Entries of a
-- case under a legal hold wait until it's released.
--
-- The server may not delete from the log. It may call this, which runs as the tables' owner and
-- keeps a year whatever it's asked, so someone who takes over the server can't hide what they did.
CREATE FUNCTION clear_audit_log(keep_days integer) RETURNS bigint
LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    cleared bigint;
BEGIN
    IF keep_days IS NULL OR keep_days < 365 THEN
        RAISE EXCEPTION 'the audit log is kept for at least 365 days';
    END IF;
    WITH gone AS (
        DELETE FROM audit_log AS a
        WHERE a.tenant = current_setting('hushfire.tenant', true)
          AND a.at < now() - make_interval(days => keep_days)
          AND NOT EXISTS (
              SELECT FROM reports AS r
              WHERE r.tenant = a.tenant AND r.id = a.report AND r.legal_hold)
        RETURNING a.tenant, a.entry, a.at, a.digest, a.fingerprint
    )
    INSERT INTO audit_log_cleared (tenant, entry, at, digest, fingerprint)
    SELECT tenant, entry, at, digest, fingerprint FROM gone;
    GET DIAGNOSTICS cleared = ROW_COUNT;
    RETURN cleared;
END
$$;
REVOKE EXECUTE ON FUNCTION clear_audit_log(integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION clear_audit_log(integer) TO hushfire_server;

-- The server says what an entry says, and nothing else: not its number, its time or its chain.
REVOKE INSERT ON audit_log FROM hushfire_server;
GRANT INSERT (tenant, level, scope, actor_kind, actor, actor_person, actor_role, action, target,
              target_person, target_thing, before, after, reason, report)
    ON audit_log TO hushfire_server;
GRANT SELECT ON audit_log_cleared TO hushfire_server;
