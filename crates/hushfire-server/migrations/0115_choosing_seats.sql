-- Whether players choose where they sit, where whoever leads the room lets them (docs/adr/0183-at-the-online-table.md).
ALTER TABLE rooms ADD COLUMN choose_seats boolean NOT NULL DEFAULT false;
