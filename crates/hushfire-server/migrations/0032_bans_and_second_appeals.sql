-- Bans from spaces and groups, and who hears an appeal
-- (docs/adr/0057-bans-and-appeals-in-spaces.md).

ALTER TABLE moderation_actions
    -- The space or group whoever did it was acting for, even if it only counts in a room. Nothing for the
    -- instance. It outlasts the place, so it refers to no table.
    ADD COLUMN acting_for uuid;
CREATE INDEX moderation_actions_acting_for ON moderation_actions (tenant, acting_for, given_at)
    WHERE acting_for IS NOT NULL;

ALTER TABLE appeals
    -- The second is to the instance's team, about what a space decided.
    ADD COLUMN round smallint NOT NULL DEFAULT 1 CHECK (round IN (1, 2)),
    -- Who hears it, as `reports` has whose queue a case is in.
    ADD COLUMN level text NOT NULL DEFAULT 'instance' CHECK (level IN ('group', 'space', 'instance')),
    ADD COLUMN scope text,
    ADD CONSTRAINT appeals_scope CHECK ((level = 'instance') = (scope IS NULL)),
    ADD CONSTRAINT appeals_second CHECK (round = 1 OR level = 'instance'),
    DROP CONSTRAINT appeals_pkey,
    ADD PRIMARY KEY (tenant, action, round);

GRANT UPDATE (level, scope) ON appeals TO hushfire_server;
