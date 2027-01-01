-- Reports from a space's rooms, or a group's (docs/adr/0056-queues-for-spaces-and-groups.md).

ALTER TABLE reports
    -- Where it happened. `level` and `scope` say whose queue it's in, which changes when it moves up. These
    -- don't, and they outlast the place, so they refer to no table.
    ADD COLUMN in_space uuid,
    ADD COLUMN in_group uuid,
    ADD CONSTRAINT reports_in_group CHECK (in_group IS NULL OR in_space IS NOT NULL);
CREATE INDEX reports_in_space ON reports (tenant, in_space) WHERE in_space IS NOT NULL;
