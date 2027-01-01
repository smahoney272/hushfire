-- The room of a listed game, and the address of one in person (docs/adr/0116-joining-a-listed-game.md).

-- The listing goes a day after its game starts, and its room can last longer, so this isn't a foreign key.
ALTER TABLE rooms ADD COLUMN listing uuid;
CREATE UNIQUE INDEX rooms_listing ON rooms (tenant, listing) WHERE listing IS NOT NULL;

-- Apart from what the listing says, which everyone it's for is shown.
ALTER TABLE listings ADD COLUMN address text;
GRANT UPDATE (address) ON listings TO hushfire_server;
