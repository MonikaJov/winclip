-- SPDX-License-Identifier: GPL-3.0-or-later

-- SQLite can't change a CHECK constraint, so the table is rebuilt with the new kind.
CREATE TABLE items_new (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    seq         INTEGER NOT NULL,
    text        TEXT NOT NULL,
    html        TEXT,
    text_hash   BLOB NOT NULL UNIQUE,
    copied_at   INTEGER NOT NULL,
    pinned      INTEGER NOT NULL DEFAULT 0,
    kind        TEXT NOT NULL DEFAULT 'text' CHECK (kind IN ('text', 'files', 'image')),
    uris        TEXT,
    image_bytes INTEGER
);

INSERT INTO items_new (id, seq, text, html, text_hash, copied_at, pinned, kind, uris)
    SELECT id, seq, text, html, text_hash, copied_at, pinned, kind, uris FROM items;

-- Keep AUTOINCREMENT's counter so IDs of deleted items are never handed out again.
UPDATE sqlite_sequence SET seq = (SELECT seq FROM sqlite_sequence WHERE name = 'items')
    WHERE name = 'items_new';

DROP TABLE items;
ALTER TABLE items_new RENAME TO items;
CREATE INDEX items_by_seq ON items (seq);
