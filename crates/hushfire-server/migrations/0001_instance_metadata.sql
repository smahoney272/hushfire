-- Facts about this installation that outlive any one process, such as the server version that
-- last started against this database. Operators and later migrations read it.
CREATE TABLE instance_metadata (
    key        text        PRIMARY KEY,
    value      text        NOT NULL,
    updated_at timestamptz NOT NULL DEFAULT now()
);
