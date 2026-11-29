-- SPDX-License-Identifier: GPL-3.0-or-later

ALTER TABLE items ADD COLUMN kind TEXT NOT NULL DEFAULT 'text' CHECK (kind IN ('text', 'files'));
ALTER TABLE items ADD COLUMN uris TEXT;
