-- Templates published for everyone who runs games here (docs/adr/0144-publishing-templates.md). Nobody is told whose one is.
ALTER TABLE listing_templates
    ADD COLUMN everyone boolean NOT NULL DEFAULT false,
    -- The action that hid it.
    ADD COLUMN hidden_by uuid,
    ADD CONSTRAINT listing_templates_everyone CHECK (NOT everyone OR scope IS NULL),
    ADD FOREIGN KEY (tenant, hidden_by) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE,
    DROP CONSTRAINT listing_templates_tenant_account_scope_name_key,
    ADD CONSTRAINT listing_templates_named UNIQUE NULLS NOT DISTINCT (tenant, account, scope, everyone, name);
CREATE INDEX listing_templates_everyone_kept ON listing_templates (tenant, kept_at) WHERE everyone;
CREATE INDEX listing_templates_hidden_by ON listing_templates (tenant, hidden_by) WHERE hidden_by IS NOT NULL;

GRANT UPDATE (hidden_by) ON listing_templates TO hushfire_server;
