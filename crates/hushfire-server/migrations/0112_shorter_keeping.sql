-- How long a space keeps what's written in it and how its games went, if that's shorter than the instance does
-- (docs/adr/0177-choosing-how-long-things-are-kept.md). Its groups go by the space's.
ALTER TABLE scopes
    ADD COLUMN keep_chat_days smallint CHECK (keep_chat_days BETWEEN 1 AND 365),
    ADD COLUMN keep_games_days smallint CHECK (keep_games_days BETWEEN 1 AND 365);
GRANT UPDATE (keep_chat_days, keep_games_days) ON scopes TO hushfire_server;

-- How many days words written in a room are kept for: its space's, if that's fewer than `most`.
CREATE FUNCTION chat_days(here text, which text, most integer) RETURNS integer
LANGUAGE sql STABLE SET search_path = public, pg_temp AS $$
    SELECT least(most, (
        SELECT p.keep_chat_days FROM rooms AS r
        JOIN scopes AS s ON s.tenant = here AND s.id = r.scope
        JOIN scopes AS p ON p.tenant = here AND p.id = coalesce(s.parent, s.id)
        WHERE r.tenant = here AND r.id = which))
$$;
REVOKE ALL ON FUNCTION chat_days(text, text, integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION chat_days(text, text, integer) TO hushfire_server;
