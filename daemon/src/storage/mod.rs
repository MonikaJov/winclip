// SPDX-License-Identifier: GPL-3.0-or-later

mod copied_files;
mod error;
mod files;
mod images;
mod limits;
mod listing;
mod pinning;
mod schema;
#[cfg(test)]
mod tests;
mod thumbnail;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

pub use error::{Error, Result};
pub use images::{AddedImage, make_thumbnail, thumbnail_exists};
use limits::MAX_ITEM_BYTES;

pub const PREVIEW_CHARS: u32 = 200;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSummary {
    pub id: u64,
    pub preview: String,
    pub has_html: bool,
    pub copied_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    Text,
    Files,
    Image,
}

impl ItemKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Files => "files",
            Self::Image => "image",
        }
    }

    fn from_db(kind: &str) -> Self {
        match kind {
            "files" => Self::Files,
            "image" => Self::Image,
            _ => Self::Text,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemDetails {
    pub summary: ItemSummary,
    pub pinned: bool,
    pub kind: ItemKind,
    pub uris: Vec<String>,
    pub image: Option<PathBuf>,
    pub thumbnail: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub text: String,
    pub html: Option<String>,
}

type Clock = Box<dyn Fn() -> i64 + Send>;

fn system_clock() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

pub struct Storage {
    conn: Connection,
    now: Clock,
    images_dir: Option<PathBuf>,
}

struct NewItem<'a> {
    kind: ItemKind,
    text: &'a str,
    html: Option<&'a str>,
    uris: Option<&'a str>,
    image_bytes: Option<i64>,
    hash: &'a [u8],
}

impl Storage {
    pub fn default_dir() -> Result<PathBuf> {
        files::default_dir()
    }

    pub fn open(dir: &Path) -> Result<Self> {
        let db_path = files::prepare(dir)?;
        let images_dir = dir.join(files::IMAGES_DIR);
        Self::init(
            Connection::open(db_path)?,
            Box::new(system_clock),
            Some(images_dir),
        )
    }

    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, Box::new(system_clock), None)
    }

    fn init(mut conn: Connection, now: Clock, images_dir: Option<PathBuf>) -> Result<Self> {
        schema::setup(&mut conn)?;
        limits::trim(&conn, now())?;
        let storage = Storage {
            conn,
            now,
            images_dir,
        };
        storage.remove_unused_images()?;
        Ok(storage)
    }

    pub fn add_item(&mut self, text: &str, html: Option<&str>) -> Result<u64> {
        if text.is_empty() {
            return Err(Error::InvalidArgument("text must not be empty".into()));
        }
        let html = html.filter(|h| !h.is_empty());
        self.check_size(text.len() + html.map_or(0, str::len))?;
        let hash = Sha256::digest(text.as_bytes());
        self.insert(&NewItem {
            kind: ItemKind::Text,
            text,
            html,
            uris: None,
            image_bytes: None,
            hash: &hash,
        })
    }

    fn check_size(&self, size: usize) -> Result<()> {
        let max = limits::get(&self.conn, &MAX_ITEM_BYTES)?;
        if size > usize::try_from(max).unwrap_or(usize::MAX) {
            return Err(Error::TooLarge { size, max });
        }
        Ok(())
    }

    fn insert(&mut self, item: &NewItem) -> Result<u64> {
        let now = (self.now)();
        let tx = self.conn.transaction()?;
        // Ordered by `seq`, not `copied_at`: two copies can happen within one second.
        let id: u64 = tx.query_row(
            "INSERT INTO items (seq, kind, text, html, uris, image_bytes, text_hash, copied_at)
             VALUES ((SELECT COALESCE(MAX(seq), 0) + 1 FROM items), ?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (text_hash) DO UPDATE SET
                 seq = excluded.seq,
                 html = excluded.html,
                 copied_at = excluded.copied_at
             RETURNING id",
            params![
                item.kind.as_str(),
                item.text,
                item.html,
                item.uris,
                item.image_bytes,
                item.hash,
                now
            ],
            |row| row.get(0),
        )?;
        limits::trim(&tx, now)?;
        tx.commit()?;
        self.remove_unused_images()?;
        Ok(id)
    }

    pub fn get_item(&self, id: u64) -> Result<Item> {
        let id = sql_id(id)?;
        self.conn
            .query_row("SELECT text, html FROM items WHERE id = ?1", [id], |row| {
                Ok(Item {
                    text: row.get(0)?,
                    html: row.get(1)?,
                })
            })
            .optional()?
            .ok_or(Error::NotFound)
    }

    pub fn delete_item(&mut self, id: u64) -> Result<()> {
        let id = sql_id(id)?;
        match self.conn.execute("DELETE FROM items WHERE id = ?1", [id])? {
            0 => Err(Error::NotFound),
            _ => self.remove_unused_images(),
        }
    }

    pub fn clear_history(&mut self) -> Result<usize> {
        let removed = self
            .conn
            .execute("DELETE FROM items WHERE NOT pinned", [])?;
        self.remove_unused_images()?;
        Ok(removed)
    }

    pub fn trim(&mut self) -> Result<usize> {
        let removed = limits::trim(&self.conn, (self.now)())?;
        self.remove_unused_images()?;
        Ok(removed)
    }
}

fn sql_id(id: u64) -> Result<i64> {
    i64::try_from(id).map_err(|_| Error::NotFound)
}
