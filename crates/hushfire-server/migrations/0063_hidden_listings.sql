-- A listing a moderator hid (docs/adr/0113-public-listings.md). It's kept until it would have gone anyway, so that
-- it can be shown again if that's undone.
ALTER TABLE listings
    ADD COLUMN hidden_by uuid,
    ADD FOREIGN KEY (tenant, hidden_by) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE;
CREATE INDEX listings_hidden_by ON listings (tenant, hidden_by) WHERE hidden_by IS NOT NULL;
GRANT UPDATE (hidden_by) ON listings TO hushfire_server;
