// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{self, DirBuilder, OpenOptions, Permissions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use super::Result;

pub(super) const DB_FILE_NAME: &str = "history.db";
pub(super) const IMAGES_DIR: &str = "images";
const DIR_MODE: u32 = 0o700;
const FILE_MODE: u32 = 0o600;

pub(super) fn default_dir() -> Result<PathBuf> {
    let data_home = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(|home| PathBuf::from(home).join(".local/share"))
                .filter(|p| p.is_absolute())
        })
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                "neither XDG_DATA_HOME nor HOME is set to an absolute path",
            )
        })?;
    Ok(data_home.join("winclip"))
}

pub(super) fn prepare(dir: &Path) -> Result<PathBuf> {
    DirBuilder::new()
        .recursive(true)
        .mode(DIR_MODE)
        .create(dir)?;
    fs::set_permissions(dir, Permissions::from_mode(DIR_MODE))?;

    // Create the file ourselves so it never exists with SQLite's default mode.
    let db_path = dir.join(DB_FILE_NAME);
    OpenOptions::new()
        .append(true)
        .create(true)
        .mode(FILE_MODE)
        .open(&db_path)?;
    fs::set_permissions(&db_path, Permissions::from_mode(FILE_MODE))?;

    Ok(db_path)
}

// Written to a temporary name first, so a crash never leaves half an image behind.
// `create_new` refuses an existing file or symbolic link instead of writing through it.
pub(super) fn write_private(dir: &Path, name: &str, data: &[u8]) -> Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(DIR_MODE)
        .create(dir)?;
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the images folder must be a folder, not a link",
        )
        .into());
    }
    fs::set_permissions(dir, Permissions::from_mode(DIR_MODE))?;
    let temp = dir.join(format!("{name}.tmp"));
    match fs::remove_file(&temp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(FILE_MODE)
        .open(&temp)?;
    file.write_all(data)?;
    file.sync_all()?;
    fs::rename(&temp, dir.join(name))?;
    Ok(())
}
