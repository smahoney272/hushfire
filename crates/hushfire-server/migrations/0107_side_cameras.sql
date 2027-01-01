-- Whether whoever leads a room lets people in a side room see each other's cameras (docs/adr/0164-cameras-in-side-rooms.md).
ALTER TABLE rooms ADD COLUMN voice_side_cameras boolean NOT NULL DEFAULT false;
