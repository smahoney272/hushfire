-- Whether whoever leads a room lets people have their cameras on in its voice (docs/adr/0157-cameras.md).
ALTER TABLE rooms ADD COLUMN voice_cameras boolean NOT NULL DEFAULT false;
