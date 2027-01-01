-- A space can ask for a pack of its own to be offered to everyone (docs/adr/0100-installing-packs.md). An operator installs it,
-- or says why not.
ALTER TABLE space_packs
    -- Since when it's been waiting for an operator, if it is.
    ADD COLUMN asked_at timestamptz,
    -- What the last operator to look at it said, if they wouldn't.
    ADD COLUMN refused_because text CHECK (length(refused_because) BETWEEN 1 AND 2000),
    ADD CONSTRAINT space_packs_one_answer CHECK (asked_at IS NULL OR refused_because IS NULL);
CREATE INDEX space_packs_asked ON space_packs (tenant, asked_at) WHERE asked_at IS NOT NULL;
GRANT UPDATE (asked_at, refused_because) ON space_packs TO hushfire_server;
