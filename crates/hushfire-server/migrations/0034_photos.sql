-- Photos people upload for their profile (docs/adr/0060-uploaded-photos.md). Only the server's own small
-- copy is kept.

CREATE TABLE photos (
    tenant  text        NOT NULL,
    -- Nobody can guess it, and whoever is shown the photo has it.
    id      uuid        NOT NULL,
    account uuid        NOT NULL,
    made_at timestamptz NOT NULL DEFAULT now(),
    jpeg    bytea       NOT NULL CHECK (length(jpeg) BETWEEN 1 AND 262144),
    -- Of the copy, so one that was taken down can't come back.
    digest  bytea       NOT NULL CHECK (length(digest) = 32),
    PRIMARY KEY (tenant, id),
    FOREIGN KEY (tenant, account) REFERENCES accounts (tenant, id) ON DELETE CASCADE
);
CREATE INDEX photos_account ON photos (tenant, account);

-- When a photo goes, it goes from the profile and from every room at once.
ALTER TABLE profiles
    ADD COLUMN photo uuid,
    ADD FOREIGN KEY (tenant, photo) REFERENCES photos (tenant, id) ON DELETE SET NULL (photo);
CREATE INDEX profiles_photo ON profiles (tenant, photo) WHERE photo IS NOT NULL;

-- The photo they had when they came in, which stays the same until they leave.
ALTER TABLE room_people
    ADD COLUMN photo uuid,
    ADD FOREIGN KEY (tenant, photo) REFERENCES photos (tenant, id) ON DELETE SET NULL (photo);
CREATE INDEX room_people_photo ON room_people (tenant, photo) WHERE photo IS NOT NULL;

-- A copy of a photo someone reported, kept exactly as long as the report.
CREATE TABLE report_photos (
    tenant text  NOT NULL,
    report uuid  NOT NULL,
    jpeg   bytea NOT NULL,
    digest bytea NOT NULL,
    PRIMARY KEY (tenant, report),
    FOREIGN KEY (tenant, report) REFERENCES reports (tenant, id) ON DELETE CASCADE
);

ALTER TABLE moderation_actions
    DROP CONSTRAINT moderation_actions_kind_check,
    ADD CONSTRAINT moderation_actions_kind_check CHECK (kind IN (
        'note', 'warning', 'mute-chat', 'mute-voice', 'remove-voice', 'remove-from-game', 'ban',
        'protective-hold', 'remove-message', 'hide-listing', 'unpublish-pack', 'force-rename',
        'lock-room', 'remove-photo'));

-- Photos moderators took down, which nobody can upload again unless that's undone.
CREATE TABLE taken_photos (
    tenant text  NOT NULL,
    digest bytea NOT NULL,
    action uuid  NOT NULL,
    PRIMARY KEY (tenant, digest, action),
    FOREIGN KEY (tenant, action) REFERENCES moderation_actions (tenant, id) ON DELETE CASCADE
);

ALTER TABLE photos ENABLE ROW LEVEL SECURITY;
ALTER TABLE photos FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON photos
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE report_photos ENABLE ROW LEVEL SECURITY;
ALTER TABLE report_photos FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON report_photos
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

ALTER TABLE taken_photos ENABLE ROW LEVEL SECURITY;
ALTER TABLE taken_photos FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON taken_photos
    USING (tenant = current_setting('hushfire.tenant', true))
    WITH CHECK (tenant = current_setting('hushfire.tenant', true));

GRANT SELECT, INSERT, DELETE ON photos TO hushfire_server;
-- Evidence, like the report it's part of.
GRANT SELECT, INSERT ON report_photos TO hushfire_server;
GRANT SELECT, INSERT, DELETE ON taken_photos TO hushfire_server;
