-- What whoever runs a room can choose for its chat (docs/adr/0086-chat-rules.md): how many seconds each
-- person waits between messages, and whether a room only for adults checks them with the word list.
ALTER TABLE rooms ADD COLUMN chat_slow smallint CHECK (chat_slow BETWEEN 1 AND 3600);
ALTER TABLE rooms ADD COLUMN chat_filter boolean NOT NULL DEFAULT false;
