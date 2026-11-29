// SPDX-License-Identifier: GPL-3.0-or-later

use sha2::{Digest, Sha256};

use super::{Error, ItemKind, NewItem, Result, Storage};

const LOCAL_FILE_PREFIX: &str = "file:///";

impl Storage {
    pub fn add_files(&mut self, uris: &[String]) -> Result<u64> {
        if uris.is_empty() {
            return Err(Error::InvalidArgument(
                "the file list must not be empty".into(),
            ));
        }
        let paths = uris
            .iter()
            .map(|uri| local_path(uri))
            .collect::<Result<Vec<_>>>()?;
        let text = paths.join("\n");
        let uri_list = uris.join("\n");
        self.check_size(text.len() + uri_list.len())?;

        // 0xFF never occurs in UTF-8, so a file list can't share a hash with a text item.
        let mut hasher = Sha256::new();
        hasher.update([0xFF]);
        hasher.update(uri_list.as_bytes());
        self.insert(&NewItem {
            kind: ItemKind::Files,
            text: &text,
            html: None,
            uris: Some(&uri_list),
            image_bytes: None,
            hash: &hasher.finalize(),
        })
    }
}

fn local_path(uri: &str) -> Result<String> {
    let invalid = || Error::InvalidArgument("files must be local file:/// URIs".into());
    let encoded = uri.strip_prefix(LOCAL_FILE_PREFIX).ok_or_else(invalid)?;
    if uri.chars().any(char::is_control) {
        return Err(invalid());
    }
    let mut bytes = vec![b'/'];
    let mut rest = encoded.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let hex = tail.get(..2).ok_or_else(invalid)?;
            let hex = std::str::from_utf8(hex).map_err(|_| invalid())?;
            bytes.push(u8::from_str_radix(hex, 16).map_err(|_| invalid())?);
            rest = &tail[2..];
        } else {
            bytes.push(byte);
            rest = tail;
        }
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}
