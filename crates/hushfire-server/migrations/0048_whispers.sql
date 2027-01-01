-- Who a whisper is to, by their seat (docs/adr/0093-whispers.md). Its readers are kept as any message's
-- are: they leave whoever it's to out if the two are kept apart, which whoever wrote it isn't told.
ALTER TABLE room_messages ADD COLUMN whispered_to integer;
ALTER TABLE room_messages ADD CONSTRAINT whisper_sealed CHECK (whispered_to IS NULL OR sealed);
