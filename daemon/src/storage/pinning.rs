// SPDX-License-Identifier: GPL-3.0-or-later

use rusqlite::{OptionalExtension, params};

use super::{Error, Result, Storage, limits, sql_id};

impl Storage {
    pub fn pin_item(&mut self, id: u64) -> Result<bool> {
        self.set_pinned(id, true)
    }

    pub fn unpin_item(&mut self, id: u64) -> Result<bool> {
        self.set_pinned(id, false)
    }

    fn set_pinned(&mut self, id: u64, pinned: bool) -> Result<bool> {
        let id = sql_id(id)?;
        let now = (self.now)();
        let tx = self.conn.transaction()?;
        let was_pinned: bool = tx
            .query_row("SELECT pinned FROM items WHERE id = ?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or(Error::NotFound)?;
        if was_pinned == pinned {
            return Ok(false);
        }
        tx.execute(
            "UPDATE items SET pinned = ?2 WHERE id = ?1",
            params![id, pinned],
        )?;
        limits::trim(&tx, now)?;
        tx.commit()?;
        self.remove_unused_images()?;
        Ok(true)
    }

    pub fn pinned_ids(&self) -> Result<Vec<u64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM items WHERE pinned ORDER BY seq DESC")?;
        let rows = stmt.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
