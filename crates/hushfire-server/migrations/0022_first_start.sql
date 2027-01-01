-- First start (docs/adr/0053-first-start.md): an instance is closed until someone with a code from the
-- server's log has made themself its operator and set it up.

-- The instances that are set up. A row is never changed or taken away, so one can't be closed again.
CREATE TABLE instance_setup (
    tenant      text        PRIMARY KEY,
    finished_at timestamptz NOT NULL DEFAULT now()
);

-- Codes that make an operator of whoever has one, until the instance is set up. Each works for a day.
CREATE TABLE setup_codes (
    tenant    text        NOT NULL,
    -- SHA-256 of the code.
    code_hash bytea       NOT NULL,
    made_at   timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, code_hash)
);

-- An instance that already has an operator was set up by hand, so it stays open. Every tenant's
-- rows are looked at here, so row-level security is lifted for the table's owner while it's done.
ALTER TABLE instance_team NO FORCE ROW LEVEL SECURITY;
INSERT INTO instance_setup (tenant)
    SELECT DISTINCT tenant FROM instance_team WHERE role = 'operator';
ALTER TABLE instance_team FORCE ROW LEVEL SECURITY;

ALTER TABLE instance_setup ENABLE ROW LEVEL SECURITY;
ALTER TABLE instance_setup FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON instance_setup
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
ALTER TABLE setup_codes ENABLE ROW LEVEL SECURITY;
ALTER TABLE setup_codes FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON setup_codes
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT ON instance_setup TO hushfire_server;
GRANT SELECT, INSERT, DELETE ON setup_codes TO hushfire_server;

-- Makes `who` an operator of the current tenant's instance, for a code that works, and returns
-- whether it did. The server can't write to `instance_team`, and this is the only way round that. It
-- does nothing once the instance is set up, so taking over the server later doesn't make an operator.
CREATE FUNCTION make_first_operator(who uuid, code bytea) RETURNS boolean
LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    here text := current_setting('hushfire.tenant', true);
BEGIN
    IF EXISTS (SELECT FROM instance_setup WHERE tenant = here)
        OR NOT EXISTS (
            SELECT FROM setup_codes
            WHERE tenant = here AND code_hash = code AND made_at > now() - interval '1 day'
        )
    THEN
        RETURN false;
    END IF;
    INSERT INTO instance_team (tenant, account, role) VALUES (here, who, 'operator')
    ON CONFLICT (tenant, account) DO UPDATE SET role = 'operator'
        WHERE instance_team.tenant = here;
    RETURN true;
END
$$;
REVOKE ALL ON FUNCTION make_first_operator(uuid, bytea) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION make_first_operator(uuid, bytea) TO hushfire_server;
