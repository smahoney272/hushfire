-- The login the server serves as (docs/adr/0027-tenancy.md). Run as the owner of the tables:
--
--   psql -v login=hushfire_app -v password=... -f server-login.sql
--
-- It belongs to hushfire_server, the role the migrations grant what the server may do, and owns
-- nothing, so it can't get past row-level security. Running it again sets the password again.
\set ON_ERROR_STOP on

SELECT 'CREATE ROLE hushfire_server NOLOGIN NOSUPERUSER NOBYPASSRLS'
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'hushfire_server')
\gexec

SELECT format('CREATE ROLE %I LOGIN NOSUPERUSER NOBYPASSRLS NOCREATEDB NOCREATEROLE', :'login')
WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname = :'login')
\gexec

SELECT format('ALTER ROLE %I PASSWORD %L', :'login', :'password')
\gexec

SELECT format('GRANT hushfire_server TO %I', :'login')
\gexec
