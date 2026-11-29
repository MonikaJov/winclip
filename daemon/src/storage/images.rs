// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use super::{Error, ItemKind, NewItem, Result, Storage, files, limits, thumbnail};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub struct AddedImage {
    pub id: u64,
    pub path: PathBuf,
    pub needs_thumbnail: bool,
}

#[must_use]
pub fn thumbnail_exists(image: &Path) -> bool {
    let Some(stem) = image
        .file_stem()
        .filter(|_| image.extension() == Some("png".as_ref()))
    else {
        return false;
    };
    let mut name = stem.to_os_string();
    name.push(".thumb.png");
    image.with_file_name(name).exists()
}

pub fn make_thumbnail(png: &[u8]) -> Result<Vec<u8>> {
    thumbnail::make(png)
}

impl Storage {
    // Only the quick part, so the item keeps its place in the history; the thumbnail is
    // made afterwards with `make_thumbnail` and stored with `finish_image`.
    pub fn add_image(&mut self, png: &[u8]) -> Result<AddedImage> {
        if !png.starts_with(PNG_SIGNATURE) {
            return Err(Error::InvalidArgument("the image must be a PNG".into()));
        }
        let max = limits::get(&self.conn, &limits::MAX_IMAGE_BYTES)?;
        if png.len() > usize::try_from(max).unwrap_or(usize::MAX) {
            return Err(Error::TooLarge {
                size: png.len(),
                max,
            });
        }
        let dir = self.images_dir.clone().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::Unsupported,
                "this storage has no image folder",
            )
        })?;

        let hash = image_hash(png);
        files::write_private(&dir, &file_name(&hash), png)?;
        let id = self.insert(&NewItem {
            kind: ItemKind::Image,
            text: "",
            html: None,
            uris: None,
            image_bytes: Some(i64::try_from(png.len()).unwrap_or(i64::MAX)),
            hash: &hash,
        })?;
        let path = dir.join(file_name(&hash));
        Ok(AddedImage {
            id,
            needs_thumbnail: !thumbnail_exists(&path),
            path,
        })
    }

    // Returns whether the history changed. A picture that turned out to be unreadable is
    // removed again; one too big to shrink keeps its placeholder; one deleted in the
    // meantime is left alone.
    pub fn finish_image(&mut self, png: &[u8], thumbnail: Result<Vec<u8>>) -> Result<bool> {
        let hash = image_hash(png);
        let stored: bool = self.conn.query_row(
            "SELECT EXISTS (SELECT 1 FROM items WHERE kind = 'image' AND text_hash = ?1)",
            [hash.as_slice()],
            |row| row.get(0),
        )?;
        let Some(dir) = self.images_dir.clone().filter(|_| stored) else {
            return Ok(false);
        };
        match thumbnail {
            Ok(thumbnail) => {
                files::write_private(&dir, &thumbnail_name(&hash), &thumbnail)?;
                Ok(true)
            }
            Err(Error::InvalidArgument(_)) => {
                self.conn.execute(
                    "DELETE FROM items WHERE kind = 'image' AND text_hash = ?1",
                    [hash.as_slice()],
                )?;
                self.remove_unused_images()?;
                Ok(true)
            }
            Err(Error::TooLarge { .. }) => Ok(false),
            Err(e) => Err(e),
        }
    }

    pub fn images_without_thumbnails(&self) -> Result<Vec<PathBuf>> {
        let Some(dir) = &self.images_dir else {
            return Ok(Vec::new());
        };
        let mut stmt = self
            .conn
            .prepare("SELECT text_hash FROM items WHERE kind = 'image'")?;
        let hashes = stmt
            .query_map([], |row| row.get::<_, Vec<u8>>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(hashes
            .iter()
            .filter(|hash| !dir.join(thumbnail_name(hash)).exists())
            .map(|hash| dir.join(file_name(hash)))
            .filter(|path| path.exists())
            .collect())
    }

    pub(super) fn image_path(&self, hash: &[u8]) -> Option<PathBuf> {
        Some(self.images_dir.as_ref()?.join(file_name(hash)))
    }

    pub(super) fn thumbnail_path(&self, hash: &[u8]) -> Option<PathBuf> {
        Some(self.images_dir.as_ref()?.join(thumbnail_name(hash)))
    }

    // Best effort: a file that can't be removed must not break copying or starting up.
    // Only names WinClip creates are touched, and never through a symbolic link.
    pub(super) fn remove_unused_images(&self) -> Result<()> {
        let Some(dir) = &self.images_dir else {
            return Ok(());
        };
        if !fs::symlink_metadata(dir).is_ok_and(|m| m.is_dir()) {
            return Ok(());
        }
        let Ok(entries) = fs::read_dir(dir) else {
            return Ok(());
        };
        let mut stmt = self
            .conn
            .prepare("SELECT text_hash FROM items WHERE kind = 'image'")?;
        let keep = stmt
            .query_map([], |row| row.get::<_, Vec<u8>>(0))?
            .map(|hash| hash.map(|h| [file_name(&h), thumbnail_name(&h)]))
            .collect::<rusqlite::Result<Vec<_>>>()?
            .into_iter()
            .flatten()
            .collect::<HashSet<_>>();
        for entry in entries.flatten() {
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            let is_file = entry.file_type().is_ok_and(|t| t.is_file());
            if is_file && is_winclip_file(name) && !keep.contains(name) {
                let _ = fs::remove_file(entry.path());
            }
        }
        Ok(())
    }
}

// 0xFE never occurs in UTF-8 and differs from the 0xFF used for file lists.
fn image_hash(png: &[u8]) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update([0xFE]);
    hasher.update(png);
    hasher.finalize().to_vec()
}

fn is_winclip_file(name: &str) -> bool {
    let name = name.strip_suffix(".tmp").unwrap_or(name);
    let Some(stem) = name.strip_suffix(".png") else {
        return false;
    };
    let hex = stem.strip_suffix(".thumb").unwrap_or(stem);
    hex.len() == 64
        && hex
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn file_name(hash: &[u8]) -> String {
    format!("{}.png", hex(hash))
}

fn thumbnail_name(hash: &[u8]) -> String {
    format!("{}.thumb.png", hex(hash))
}

fn hex(hash: &[u8]) -> String {
    let mut text = String::with_capacity(hash.len() * 2);
    for byte in hash {
        let _ = write!(text, "{byte:02x}");
    }
    text
}
