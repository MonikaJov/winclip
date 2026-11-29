// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use zbus::Connection;
use zbus::object_server::SignalEmitter;

use super::daemon::lock;
use super::{Daemon, Error, OBJECT_PATH};
use crate::storage::{self, Storage};

struct Job {
    image: PathBuf,
    emitter: SignalEmitter<'static>,
}

// One image at a time, read from its saved file, so a burst of copies queues up as file
// paths instead of pictures in memory. The worker starts with the first job, so creating
// the daemon doesn't need a running async runtime.
pub(super) struct Queue {
    storage: Arc<Mutex<Storage>>,
    sender: OnceLock<UnboundedSender<Job>>,
}

impl Queue {
    pub(super) fn new(storage: Arc<Mutex<Storage>>) -> Self {
        Self {
            storage,
            sender: OnceLock::new(),
        }
    }

    pub(super) fn push(&self, image: PathBuf, emitter: SignalEmitter<'static>) {
        let sender = self.sender.get_or_init(|| start(Arc::clone(&self.storage)));
        let _ = sender.send(Job { image, emitter });
    }
}

fn start(storage: Arc<Mutex<Storage>>) -> UnboundedSender<Job> {
    let (sender, mut jobs) = unbounded_channel::<Job>();
    tokio::spawn(async move {
        while let Some(job) = jobs.recv().await {
            if storage::thumbnail_exists(&job.image) {
                continue;
            }
            let storage = Arc::clone(&storage);
            let changed = tokio::task::spawn_blocking(move || {
                let png = match fs::read(&job.image) {
                    Ok(png) => png,
                    // Deleted before its turn came: nothing left to do.
                    Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
                    Err(e) => return Err(e.into()),
                };
                let thumbnail = storage::make_thumbnail(&png);
                lock(&storage).finish_image(&png, thumbnail)
            })
            .await;
            match changed {
                Ok(Ok(true)) => {
                    let _ = Daemon::history_changed(&job.emitter).await;
                }
                Ok(Ok(false)) => {}
                Ok(Err(e)) => eprintln!("winclip-daemon: making a thumbnail failed: {e}"),
                Err(e) => eprintln!("winclip-daemon: making a thumbnail failed: {e}"),
            }
        }
    });
    sender
}

// Catches up on images whose thumbnail was never made, e.g. if the daemon was stopped.
pub async fn make_missing(connection: &Connection) -> Result<(), Error> {
    let iface = connection
        .object_server()
        .interface::<_, Daemon>(OBJECT_PATH)
        .await?;
    let daemon = iface.get().await;
    let images = daemon
        .with_storage(|s| s.images_without_thumbnails())
        .await?;
    for image in images {
        daemon
            .thumbnails
            .push(image, iface.signal_emitter().to_owned());
    }
    Ok(())
}
