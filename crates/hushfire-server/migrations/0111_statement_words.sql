-- Words for statements of reasons, and counts for a transparency report
-- (docs/adr/0176-statement-words-and-transparency-counts.md).

-- What an operator would have moderators start from, in place of the app's own words.
CREATE TABLE statement_words (
    tenant     text        NOT NULL,
    -- The language they're in, as the app calls it.
    language   text        NOT NULL CHECK (language ~ '^[A-Za-z0-9-]{2,35}$'),
    -- What's done, or empty for anything.
    kind       text        NOT NULL,
    rule       text        NOT NULL,
    words      text        NOT NULL CHECK (length(words) BETWEEN 1 AND 1000),
    changed_at timestamptz NOT NULL DEFAULT now(),
    PRIMARY KEY (tenant, language, kind, rule)
);

-- What was decided in each month that has ended. The cases themselves are deleted in time, and these have nobody in
-- them. A month is counted once, so nothing changes or deletes a row.
CREATE TABLE transparency_counts (
    tenant  text   NOT NULL,
    -- Its first day, in UTC.
    month   date   NOT NULL,
    counted text   NOT NULL CHECK (
        counted IN ('report', 'flag', 'hours', 'action', 'automatic', 'appeal', 'referral')),
    -- The rule, kind, outcome or authority it counts, and what it's split by.
    name    text   NOT NULL,
    result  text   NOT NULL,
    amount  bigint NOT NULL CHECK (amount >= 0),
    PRIMARY KEY (tenant, month, counted, name, result)
);

ALTER TABLE statement_words ENABLE ROW LEVEL SECURITY;
ALTER TABLE statement_words FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON statement_words
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));
ALTER TABLE transparency_counts ENABLE ROW LEVEL SECURITY;
ALTER TABLE transparency_counts FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON transparency_counts
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, UPDATE, DELETE ON statement_words TO hushfire_server;
GRANT SELECT, INSERT ON transparency_counts TO hushfire_server;
