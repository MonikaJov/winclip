-- SPDX-License-Identifier: GPL-3.0-or-later

ALTER TABLE items ADD COLUMN pinned INTEGER NOT NULL DEFAULT 0;
