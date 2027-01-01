-- Reporting (docs/design/safety.md section 4).
--
-- Someone without an account describes what they're reporting in the web form, which may be
-- anything here, so the server can't say what kind of thing it is.
ALTER TABLE reports
    DROP CONSTRAINT reports_about_check,
    ADD CONSTRAINT reports_about_check CHECK (about IN (
        'person', 'message', 'voice', 'listing', 'space', 'group', 'pack', 'recap', 'described')),
    DROP CONSTRAINT reports_about_id,
    ADD CONSTRAINT reports_about_id CHECK (
        (about IN ('person', 'voice', 'described')) = (about_id IS NULL));

-- A room's reports: how many one person has made lately, and which belong to one case.
CREATE INDEX reports_room ON reports (tenant, room, created_at) WHERE room IS NOT NULL;
