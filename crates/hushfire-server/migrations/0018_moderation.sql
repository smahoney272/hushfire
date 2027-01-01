-- Moderation (docs/design/safety.md section 5, docs/adr/0046-cases-statements-and-appeals.md).

-- Who runs the instance. The server can only read it: its operator changes it with a command that
-- connects as the tables' owner, so someone who takes over the server can't make themself one.
CREATE TABLE instance_team (
    tenant   text        NOT NULL,
    account  uuid        NOT NULL,
    role     text        NOT NULL CHECK (role IN ('operator', 'moderator')),
    added_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, account),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

-- A case is its first report. Later ones about the same person in the same game are part of it,
-- and only the first's status, moderator and outcome count.
ALTER TABLE reports
    ADD COLUMN part_of uuid,
    ADD COLUMN claimed_at timestamptz,
    -- What reporters are told was decided, in the moderator's words.
    ADD COLUMN told text CHECK (length(told) <= 1000),
    ADD CONSTRAINT reports_part_of_other CHECK (part_of <> id),
    ADD CONSTRAINT reports_part_of FOREIGN KEY (tenant, part_of)
        REFERENCES reports (tenant, id) ON DELETE CASCADE;
CREATE INDEX reports_parts ON reports (tenant, part_of) WHERE part_of IS NOT NULL;

-- The accounts in the room when a report was made. None of them may handle it.
CREATE TABLE report_present (
    tenant  text NOT NULL,
    report  uuid NOT NULL,
    account uuid NOT NULL,
    PRIMARY KEY (tenant, report, account),
    FOREIGN KEY (tenant, report) REFERENCES reports (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);

ALTER TABLE moderation_actions
    -- Which rule it was under, for the statement of reasons.
    ADD COLUMN rule text CHECK (rule IN (
        'abuse', 'identity-harassment', 'child-safety', 'threats', 'intimate-images', 'spam',
        'cheating', 'underage', 'content-policy', 'other')),
    -- When the person it was done to saw it.
    ADD COLUMN seen_at timestamptz;

-- One appeal for each action.
CREATE TABLE appeals (
    tenant     text        NOT NULL,
    action     uuid        NOT NULL,
    made_at    timestamptz NOT NULL DEFAULT now(),
    words      text        NOT NULL CHECK (length(words) BETWEEN 1 AND 4000),
    -- How to reply, if they want a reply.
    contact    text        CHECK (length(contact) <= 300),
    outcome    text        CHECK (outcome IN ('upheld', 'overturned')),
    decided_at timestamptz,
    decided_by uuid,
    reason     text        CHECK (length(reason) BETWEEN 1 AND 1000),
    PRIMARY KEY (tenant, action),
    FOREIGN KEY (tenant, action) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, decided_by)
        REFERENCES accounts (tenant, id) ON DELETE SET NULL (decided_by),
    CONSTRAINT appeals_decided CHECK (
        (outcome IS NULL) = (decided_at IS NULL) AND (outcome IS NULL) = (reason IS NULL))
);
CREATE INDEX appeals_waiting ON appeals (tenant, made_at) WHERE outcome IS NULL;

ALTER TABLE rooms
    -- Nobody else can join a locked room. The Narrator can undo only their own lock.
    ADD COLUMN locked text CHECK (locked IN ('narrator', 'moderator')),
    -- The highest number anyone in the room has had. Reports and actions name a guest by theirs, so
    -- nobody else may ever get it. Rooms made before this count from the people in them.
    ADD COLUMN last_person integer NOT NULL DEFAULT 0;

ALTER TABLE instance_team ENABLE ROW LEVEL SECURITY;
ALTER TABLE instance_team FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON instance_team
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
ALTER TABLE report_present ENABLE ROW LEVEL SECURITY;
ALTER TABLE report_present FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON report_present
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
ALTER TABLE appeals ENABLE ROW LEVEL SECURITY;
ALTER TABLE appeals FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON appeals
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT ON instance_team TO hushfire_server;
GRANT SELECT, INSERT ON report_present, appeals TO hushfire_server;
GRANT UPDATE (outcome, decided_at, decided_by, reason) ON appeals TO hushfire_server;
GRANT UPDATE (claimed_at, told) ON reports TO hushfire_server;
GRANT UPDATE (seen_at) ON moderation_actions TO hushfire_server;

-- Deletes the current tenant's cases closed more than `keep_days` ago, with their evidence, and
-- returns how many. A case under a legal hold waits, and so does one with an appeal undecided.
-- Like `clear_audit_log`, it keeps a year whatever it's asked, which outlasts the time to appeal.
CREATE FUNCTION clear_reports(keep_days integer) RETURNS bigint
LANGUAGE plpgsql SECURITY DEFINER SET search_path = public, pg_temp AS $$
DECLARE
    cleared bigint;
BEGIN
    IF keep_days IS NULL OR keep_days < 365 THEN
        RAISE EXCEPTION 'reports are kept for at least 365 days';
    END IF;
    DELETE FROM reports AS r
    WHERE r.tenant = current_setting('hushfire.tenant', true)
      AND r.part_of IS NULL AND r.status = 'closed' AND NOT r.legal_hold
      AND r.closed_at < now() - make_interval(days => keep_days)
      AND NOT EXISTS (
          SELECT FROM moderation_actions AS a
          JOIN appeals AS p ON p.tenant = a.tenant AND p.action = a.id
          WHERE a.tenant = r.tenant AND a.report = r.id AND p.outcome IS NULL);
    GET DIAGNOSTICS cleared = ROW_COUNT;
    RETURN cleared;
END
$$;
REVOKE EXECUTE ON FUNCTION clear_reports(integer) FROM PUBLIC;
GRANT EXECUTE ON FUNCTION clear_reports(integer) TO hushfire_server;
