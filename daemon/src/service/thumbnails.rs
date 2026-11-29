// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use zbus::Connection;
use zbus::object_server::SignalEmitter;

use super::{Daemon, Error, OBJECT_PATH, lock};
use crate::storage::{self, Storage};

// Makes thumbnails in the background, one after another, and announces each one.
pub(super) fn spawn(
    storage: Arc<Mutex<Storage>>,
    pictures: Vec<Picture>,
    emitter: SignalEmitter<'static>,
) {
    tokio::spawn(async move {
        for picture in pictures {
            let storage = Arc::clone(&storage);
            let changed = tokio::task::spawn_blocking(move || {
                let png = match picture {
                    Picture::Data(png) => png,
                    Picture::File(path) => fs::read(path)?,
                };
                let thumbnail = storage::make_thumbnail(&png);
                lock(&storage).finish_image(&png, thumbnail)
            })
            .await;
            match changed {
                Ok(Ok(true)) => {
                    let _ = Daemon::history_changed(&emitter).await;
                }
                Ok(Ok(false)) => {}
                Ok(Err(e)) => eprintln!("winclip-daemon: making a thumbnail failed: {e}"),
                Err(e) => eprintln!("winclip-daemon: making a thumbnail failed: {e}"),
            }
        }
    });
}

pub(super) enum Picture {
    Data(Vec<u8>),
    File(PathBuf),
}

// Catches up on images whose thumbnail was never made, e.g. if the daemon was stopped.
pub async fn make_missing(connection: &Connection) -> Result<(), Error> {
    let iface = connection
        .object_server()
        .interface::<_, Daemon>(OBJECT_PATH)
        .await?;
    let daemon = iface.get().await;
    let paths = daemon
        .with_storage(|s| s.images_without_thumbnails())
        .await?;
    if !paths.is_empty() {
        let pictures = paths.into_iter().map(Picture::File).collect();
        spawn(
            Arc::clone(&daemon.storage),
            pictures,
            iface.signal_emitter().to_owned(),
        );
    }
    Ok(())
}
