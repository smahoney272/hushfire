-- Tenancy (docs/adr/0027-tenancy.md).
--
-- Every table with a tenant's data carries `tenant`, and every primary key and reference includes
-- it, so the database refuses a row in one tenant that points at a row in another.
--
-- Row-level security is a second guard behind the server's types. A row is seen and written only
-- when its tenant is the transaction's `hushfire.tenant` setting, which the server sets at the
-- start of every transaction (db::begin). With no setting, a query sees no rows.
--
-- The server serves as a login that belongs to `hushfire_server`, a role that owns nothing and
-- can't bypass these policies. Migrations run as the role that owns the tables. FORCE makes the
-- owner obey the policies too, so a later migration that moves data sets `hushfire.tenant` for
-- each tenant it touches. Only a superuser, or a role with BYPASSRLS, gets past them.
--
-- Rule for every later migration: a new tenant table gets `tenant` in its key and references, its
-- policy and its grant here, in the same migration. A test fails on any table without them.

-- The role the server's login belongs to. Every database on a Postgres server shares its roles,
-- so this makes it only if nobody has.
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'hushfire_server') THEN
        BEGIN
            CREATE ROLE hushfire_server NOLOGIN NOSUPERUSER NOBYPASSRLS;
        EXCEPTION WHEN duplicate_object OR unique_violation THEN
            -- Another database's migration made it at the same moment.
            NULL;
        END;
    END IF;
END
$$;

-- Keys that include the tenant. The references go first, then the keys they point at.
ALTER TABLE room_people DROP CONSTRAINT room_people_room_fkey;
ALTER TABLE room_games DROP CONSTRAINT room_games_room_fkey;
ALTER TABLE room_batches DROP CONSTRAINT room_batches_room_game_fkey;
ALTER TABLE room_texts DROP CONSTRAINT room_texts_room_game_fkey;

ALTER TABLE rooms ALTER COLUMN tenant DROP DEFAULT;
ALTER TABLE rooms
    ADD CONSTRAINT rooms_tenant_id CHECK (tenant ~ '^[a-z0-9]+(-[a-z0-9]+)*$' AND length(tenant) <= 32);
ALTER TABLE rooms DROP CONSTRAINT rooms_pkey;
ALTER TABLE rooms ADD PRIMARY KEY (tenant, id);

ALTER TABLE room_people ADD COLUMN tenant text;
UPDATE room_people AS p SET tenant = r.tenant FROM rooms AS r WHERE r.id = p.room;
ALTER TABLE room_people ALTER COLUMN tenant SET NOT NULL;
ALTER TABLE room_people DROP CONSTRAINT room_people_pkey;
ALTER TABLE room_people ADD PRIMARY KEY (tenant, room, person);
ALTER TABLE room_people
    ADD FOREIGN KEY (tenant, room) REFERENCES rooms (tenant, id) ON DELETE CASCADE;

ALTER TABLE room_games ADD COLUMN tenant text;
UPDATE room_games AS g SET tenant = r.tenant FROM rooms AS r WHERE r.id = g.room;
ALTER TABLE room_games ALTER COLUMN tenant SET NOT NULL;
ALTER TABLE room_games DROP CONSTRAINT room_games_pkey;
ALTER TABLE room_games ADD PRIMARY KEY (tenant, room, game);
ALTER TABLE room_games
    ADD FOREIGN KEY (tenant, room) REFERENCES rooms (tenant, id) ON DELETE CASCADE;

ALTER TABLE room_batches ADD COLUMN tenant text;
UPDATE room_batches AS b SET tenant = r.tenant FROM rooms AS r WHERE r.id = b.room;
ALTER TABLE room_batches ALTER COLUMN tenant SET NOT NULL;
ALTER TABLE room_batches DROP CONSTRAINT room_batches_pkey;
ALTER TABLE room_batches ADD PRIMARY KEY (tenant, room, game, batch);
ALTER TABLE room_batches
    ADD FOREIGN KEY (tenant, room, game) REFERENCES room_games (tenant, room, game)
        ON DELETE CASCADE;

ALTER TABLE room_texts ADD COLUMN tenant text;
UPDATE room_texts AS t SET tenant = r.tenant FROM rooms AS r WHERE r.id = t.room;
ALTER TABLE room_texts ALTER COLUMN tenant SET NOT NULL;
ALTER TABLE room_texts DROP CONSTRAINT room_texts_pkey;
ALTER TABLE room_texts ADD PRIMARY KEY (tenant, room, game, id);
ALTER TABLE room_texts
    ADD FOREIGN KEY (tenant, room, game) REFERENCES room_games (tenant, room, game)
        ON DELETE CASCADE;

-- The sweep deletes rooms by age within a tenant.
DROP INDEX rooms_active_at;
CREATE INDEX rooms_active_at ON rooms (tenant, active_at);
DROP INDEX room_texts_written_at;
CREATE INDEX room_texts_written_at ON room_texts (tenant, written_at);

-- One policy on each tenant table: its own tenant's rows, and nothing else.
ALTER TABLE rooms ENABLE ROW LEVEL SECURITY;
ALTER TABLE rooms FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON rooms
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE room_people ENABLE ROW LEVEL SECURITY;
ALTER TABLE room_people FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON room_people
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE room_games ENABLE ROW LEVEL SECURITY;
ALTER TABLE room_games FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON room_games
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE room_batches ENABLE ROW LEVEL SECURITY;
ALTER TABLE room_batches FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON room_batches
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE room_texts ENABLE ROW LEVEL SECURITY;
ALTER TABLE room_texts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON room_texts
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

-- What the server may do. It reads and writes rows, and changes no table.
GRANT USAGE ON SCHEMA public TO hushfire_server;
GRANT SELECT, INSERT, UPDATE, DELETE ON rooms, room_people, room_games, room_batches, room_texts
    TO hushfire_server;
-- Facts about the installation, not any tenant's. The server reads them.
GRANT SELECT ON instance_metadata TO hushfire_server;
