// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite::params;

use super::{ItemDetails, ItemKind, ItemSummary, PREVIEW_CHARS, Result, Storage};

// SQLite treats a negative LIMIT as "no limit".
fn sql_limit(limit: u32) -> i64 {
    if limit == 0 { -1 } else { i64::from(limit) }
}

impl Storage {
    pub fn get_history(&self, limit: u32) -> Result<Vec<ItemSummary>> {
        self.query_summaries("", limit)
    }

    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<ItemSummary>> {
        self.query_summaries(query, limit)
    }

    fn query_summaries(&self, query: &str, limit: u32) -> Result<Vec<ItemSummary>> {
        let limit = sql_limit(limit);
        let mut stmt = self.conn.prepare(
            "SELECT id, substr(text, 1, ?1), html IS NOT NULL, copied_at
             FROM items
             WHERE ?2 = '' OR winclip_contains(text, ?2)
             ORDER BY seq DESC
             LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![PREVIEW_CHARS, query.to_lowercase(), limit], |row| {
            Ok(ItemSummary {
                id: row.get(0)?,
                preview: row.get(1)?,
                has_html: row.get(2)?,
                copied_at: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn list_items(&self, limit: u32) -> Result<Vec<ItemDetails>> {
        let limit = sql_limit(limit);
        let mut stmt = self.conn.prepare(
            "SELECT id, substr(text, 1, ?1), html IS NOT NULL, copied_at, pinned, kind, uris,
                    text_hash
             FROM items
             ORDER BY seq DESC
             LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![PREVIEW_CHARS, limit], |row| {
            let kind = ItemKind::from_db(&row.get::<_, String>(5)?);
            let uris: Option<String> = row.get(6)?;
            let hash: Vec<u8> = row.get(7)?;
            Ok(ItemDetails {
                summary: ItemSummary {
                    id: row.get(0)?,
                    preview: row.get(1)?,
                    has_html: row.get(2)?,
                    copied_at: row.get(3)?,
                },
                pinned: row.get(4)?,
                kind,
                uris: uris
                    .unwrap_or_default()
                    .lines()
                    .map(str::to_owned)
                    .collect(),
                image: (kind == ItemKind::Image)
                    .then(|| self.image_path(&hash))
                    .flatten(),
                thumbnail: (kind == ItemKind::Image)
                    .then(|| self.thumbnail_path(&hash))
                    .flatten()
                    .filter(|path| path.exists()),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
