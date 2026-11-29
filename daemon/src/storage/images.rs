// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;
use std::fmt::Write;
use std::fs;
use std::io;
use std::path::PathBuf;

use sha2::{Digest, Sha256};

use super::{Error, ItemKind, NewItem, Result, Storage, files, limits, thumbnail};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub struct PreparedImage {
    png: Vec<u8>,
    thumbnail: Vec<u8>,
}

// The slow part (decoding, shrinking), kept apart so it runs without holding the storage.
pub fn prepare_image(png: Vec<u8>) -> Result<PreparedImage> {
    if !png.starts_with(PNG_SIGNATURE) {
        return Err(Error::InvalidArgument("the image must be a PNG".into()));
    }
    let largest = *limits::MAX_IMAGE_BYTES.range.end();
    if png.len() > usize::try_from(largest).unwrap_or(usize::MAX) {
        return Err(Error::TooLarge {
            size: png.len(),
            max: largest,
        });
    }
    let thumbnail = thumbnail::make(&png)?;
    Ok(PreparedImage { png, thumbnail })
}

impl Storage {
    pub fn add_image(&mut self, png: &[u8]) -> Result<u64> {
        self.add_prepared_image(&prepare_image(png.to_vec())?)
    }

    pub fn add_prepared_image(&mut self, image: &PreparedImage) -> Result<u64> {
        let png = image.png.as_slice();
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

        // 0xFE never occurs in UTF-8 and differs from the 0xFF used for file lists.
        let mut hasher = Sha256::new();
        hasher.update([0xFE]);
        hasher.update(png);
        let hash = hasher.finalize();
        files::write_private(&dir, &file_name(&hash), png)?;
        files::write_private(&dir, &thumbnail_name(&hash), &image.thumbnail)?;

        self.insert(&NewItem {
            kind: ItemKind::Image,
            text: "",
            html: None,
            uris: None,
            image_bytes: Some(i64::try_from(png.len()).unwrap_or(i64::MAX)),
            hash: &hash,
        })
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
