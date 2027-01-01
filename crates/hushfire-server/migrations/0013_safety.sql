-- The safety data model (docs/design/safety.md): blocks, reports, moderation actions and the
-- audit log, and stricter columns for an account's age.
--
-- Every table carries `tenant`, and every key and reference includes it, with its row-level
-- security policy and its grant here (ADR 0027).
--
-- Reports, actions and the log are records of what happened, so the server's grants let it add to
-- them and change only what moves on, such as a report's status. It can't rewrite evidence or a
-- reason, or delete any of them. The work that builds retention adds what that needs.
--
-- They outlive the accounts they're about (ADR 0026). When an account is deleted, a report and an
-- action keep their place and lose the account's id: a `NULL` where the kind says there was an
-- account is a former account. The audit log keeps the id, which then leads nowhere, because
-- nothing in the log may change.
--
-- `level` is where something belongs or applies, and `scope` which room, group or space that is.
-- The instance has none. Rooms are deleted long before reports are, and groups and spaces aren't
-- built yet, so `scope` refers to no table. A guest is a number within one room, so they appear
-- only beside that room.

-- Ages were checked for people in rooms from the start (0003), but not for accounts.
ALTER TABLE accounts
    ADD CONSTRAINT accounts_age_band CHECK (age_band IN ('13-15', '16-17', '18+')),
    ADD CONSTRAINT accounts_age_given CHECK (age_given IN ('declared'));

-- One account has blocked another. It works both ways, but only the blocker can see or undo it.
CREATE TABLE blocks (
    tenant     text        NOT NULL,
    blocker    uuid        NOT NULL,
    blocked    uuid        NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, blocker, blocked),
    FOREIGN KEY (tenant, blocker) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    FOREIGN KEY (tenant, blocked) REFERENCES accounts (tenant, id) ON DELETE CASCADE,
    CONSTRAINT blocks_someone_else CHECK (blocker <> blocked)
);
CREATE INDEX blocks_blocked ON blocks (tenant, blocked);

CREATE TABLE reports (
    tenant          text        NOT NULL,
    id              uuid        NOT NULL,
    created_at      timestamptz NOT NULL DEFAULT now(),
    -- Whose queue it's in. It changes when a case moves up.
    level           text        NOT NULL CHECK (level IN ('room', 'group', 'space', 'instance')),
    scope           text,
    -- Where it happened, if that was in a room, and in which of its games.
    room            text,
    game            integer,
    -- Who reported it: `account`, `guest`, or `visitor` for the web form, which needs neither.
    reporter_kind   text        NOT NULL,
    reporter        uuid,
    reporter_person integer,
    -- What was reported, and its id if it's a thing rather than a person or something said aloud.
    about           text        NOT NULL CHECK (about IN (
        'person', 'message', 'voice', 'listing', 'space', 'group', 'pack', 'recap')),
    about_id        text,
    -- Whoever it's about, or who said or made it, if that's known.
    subject         uuid,
    subject_person  integer,
    category        text        NOT NULL CHECK (category IN (
        'abuse', 'identity-harassment', 'child-safety', 'threats', 'intimate-images', 'spam',
        'cheating', 'underage', 'content-policy', 'other')),
    -- What the reporter wrote.
    words           text        NOT NULL CHECK (length(words) <= 4000),
    -- What the reporter could see, fixed when they reported it.
    evidence        jsonb       NOT NULL,
    status          text        NOT NULL DEFAULT 'open'
        CHECK (status IN ('open', 'claimed', 'closed')),
    -- The moderator dealing with it.
    claimed_by      uuid,
    outcome         text        CHECK (outcome IN ('action', 'no-action')),
    closed_at       timestamptz,
    -- Kept whatever its age, until the hold is released.
    legal_hold      boolean     NOT NULL DEFAULT false,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, reporter) REFERENCES accounts (tenant, id) ON DELETE SET NULL (reporter),
    FOREIGN KEY (tenant, subject) REFERENCES accounts (tenant, id) ON DELETE SET NULL (subject),
    FOREIGN KEY (tenant, claimed_by)
        REFERENCES accounts (tenant, id) ON DELETE SET NULL (claimed_by),
    CONSTRAINT reports_scope CHECK ((level = 'instance') = (scope IS NULL)),
    CONSTRAINT reports_game CHECK (game IS NULL OR room IS NOT NULL),
    CONSTRAINT reports_reporter CHECK (CASE reporter_kind
        WHEN 'account' THEN reporter_person IS NULL
        WHEN 'guest' THEN reporter IS NULL AND reporter_person IS NOT NULL AND room IS NOT NULL
        WHEN 'visitor' THEN reporter IS NULL AND reporter_person IS NULL
        ELSE false END),
    CONSTRAINT reports_about_id CHECK ((about IN ('person', 'voice')) = (about_id IS NULL)),
    CONSTRAINT reports_subject CHECK (
        subject_person IS NULL OR (subject IS NULL AND room IS NOT NULL)),
    CONSTRAINT reports_closed CHECK (
        (status = 'closed') = (outcome IS NOT NULL) AND (status = 'closed') = (closed_at IS NOT NULL))
);
-- Each level's queue, oldest first.
CREATE INDEX reports_queue ON reports (tenant, level, scope, created_at) WHERE status <> 'closed';
CREATE INDEX reports_reporter ON reports (tenant, reporter);
CREATE INDEX reports_subject ON reports (tenant, subject);
CREATE INDEX reports_claimed_by ON reports (tenant, claimed_by);

CREATE TABLE moderation_actions (
    tenant         text        NOT NULL,
    id             uuid        NOT NULL,
    -- The report it answers, if any.
    report         uuid,
    level          text        NOT NULL CHECK (level IN ('room', 'group', 'space', 'instance')),
    scope          text,
    kind           text        NOT NULL CHECK (kind IN (
        'note', 'warning', 'mute-chat', 'mute-voice', 'remove-voice', 'remove-from-game', 'ban',
        'protective-hold', 'remove-message', 'hide-listing', 'unpublish-pack', 'force-rename',
        'lock-room')),
    -- Whom it's done to: an account, or a guest of the room it applies in. For something a person
    -- made, this is whoever made it.
    subject        uuid,
    subject_person integer,
    -- The message, listing or pack it's done to.
    content        text,
    -- Who did it: an account, a guest who is the room's Narrator, or an automatic check.
    given_by_kind  text        NOT NULL,
    given_by       uuid,
    given_person   integer,
    -- Why, in the moderator's words. For anything but a note, the person it's done to is told this.
    reason         text        NOT NULL CHECK (length(reason) BETWEEN 1 AND 4000),
    given_at       timestamptz NOT NULL DEFAULT now(),
    -- When it ends by itself. A ban with none is permanent.
    ends_at        timestamptz,
    -- When it was ended early. Who did that, and why, is in the audit log.
    lifted_at      timestamptz,
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, report) REFERENCES reports (tenant, id) ON DELETE SET NULL (report),
    FOREIGN KEY (tenant, subject) REFERENCES accounts (tenant, id) ON DELETE SET NULL (subject),
    FOREIGN KEY (tenant, given_by) REFERENCES accounts (tenant, id) ON DELETE SET NULL (given_by),
    CONSTRAINT moderation_actions_scope CHECK ((level = 'instance') = (scope IS NULL)),
    CONSTRAINT moderation_actions_subject CHECK (
        subject_person IS NULL OR (subject IS NULL AND level = 'room')),
    CONSTRAINT moderation_actions_content CHECK (
        (kind IN ('remove-message', 'hide-listing', 'unpublish-pack')) = (content IS NOT NULL)),
    CONSTRAINT moderation_actions_given_by CHECK (CASE given_by_kind
        WHEN 'account' THEN given_person IS NULL
        WHEN 'guest' THEN given_by IS NULL AND given_person IS NOT NULL AND level = 'room'
        WHEN 'system' THEN given_by IS NULL AND given_person IS NULL
        ELSE false END),
    CONSTRAINT moderation_actions_ends CHECK (CASE
        WHEN kind IN ('mute-chat', 'mute-voice') THEN ends_at IS NOT NULL
        WHEN kind = 'ban' THEN true
        ELSE ends_at IS NULL END AND ends_at > given_at)
);
CREATE INDEX moderation_actions_subject ON moderation_actions (tenant, subject, given_at);
CREATE INDEX moderation_actions_given_by ON moderation_actions (tenant, given_by);
CREATE INDEX moderation_actions_report ON moderation_actions (tenant, report);

-- What moderators and operators did. Entries are only ever added, so nothing here refers to a
-- table whose rows can go, and an entry names people by id, never by name.
CREATE TABLE audit_log (
    tenant        text        NOT NULL,
    -- Counts up across the instance. A gap is a transaction that didn't finish.
    entry         bigint      GENERATED ALWAYS AS IDENTITY,
    at            timestamptz NOT NULL DEFAULT now(),
    -- Where they acted.
    level         text        NOT NULL CHECK (level IN ('room', 'group', 'space', 'instance')),
    scope         text,
    -- Who did it, and the role they did it in.
    actor_kind    text        NOT NULL,
    actor         uuid,
    actor_person  integer,
    actor_role    text        CHECK (actor_role IN ('narrator', 'moderator', 'admin', 'operator')),
    -- What was done, such as `action-taken`.
    action        text        NOT NULL CHECK (action ~ '^[a-z]+(-[a-z]+)*$'),
    -- To whom, or to what.
    target        uuid,
    target_person integer,
    target_thing  text,
    before        jsonb,
    after         jsonb,
    reason        text,
    -- The case it was part of.
    report        uuid,
    PRIMARY KEY (tenant, entry),
    CONSTRAINT audit_log_scope CHECK ((level = 'instance') = (scope IS NULL)),
    CONSTRAINT audit_log_actor CHECK (CASE actor_kind
        WHEN 'account' THEN
            actor IS NOT NULL AND actor_person IS NULL AND actor_role IS NOT NULL
        WHEN 'guest' THEN
            actor IS NULL AND actor_person IS NOT NULL AND actor_role IS NOT NULL
            AND level = 'room'
        WHEN 'system' THEN actor IS NULL AND actor_person IS NULL AND actor_role IS NULL
        ELSE false END),
    CONSTRAINT audit_log_target CHECK (
        target_person IS NULL OR (target IS NULL AND level = 'room'))
);
CREATE INDEX audit_log_scope ON audit_log (tenant, level, scope, entry);
CREATE INDEX audit_log_target ON audit_log (tenant, target, entry);

ALTER TABLE blocks ENABLE ROW LEVEL SECURITY;
ALTER TABLE blocks FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON blocks
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE reports ENABLE ROW LEVEL SECURITY;
ALTER TABLE reports FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON reports
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE moderation_actions ENABLE ROW LEVEL SECURITY;
ALTER TABLE moderation_actions FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON moderation_actions
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE audit_log ENABLE ROW LEVEL SECURITY;
ALTER TABLE audit_log FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON audit_log
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON blocks TO hushfire_server;
GRANT SELECT, INSERT ON reports, moderation_actions, audit_log TO hushfire_server;
GRANT UPDATE (level, scope, status, claimed_by, outcome, closed_at, legal_hold)
    ON reports TO hushfire_server;
GRANT UPDATE (lifted_at) ON moderation_actions TO hushfire_server;
