// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zbus::Connection;
use zbus::object_server::SignalEmitter;

use super::{Daemon, Error, OBJECT_PATH, thumbnails};
use crate::storage::{self, Storage};

impl Daemon {
    #[must_use]
    pub fn new(storage: Storage) -> Self {
        let storage = Arc::new(Mutex::new(storage));
        Self {
            thumbnails: thumbnails::Queue::new(Arc::clone(&storage)),
            storage,
        }
    }

    pub(super) async fn with_storage<T, F>(&self, work: F) -> Result<T, Error>
    where
        T: Send + 'static,
        F: FnOnce(&mut Storage) -> storage::Result<T> + Send + 'static,
    {
        let storage = Arc::clone(&self.storage);
        let result = tokio::task::spawn_blocking(move || work(&mut lock(&storage)))
            .await
            .map_err(|e| Error::Failed(e.to_string()))?;
        Ok(result?)
    }

    pub(super) async fn notify_if(changed: bool, emitter: &SignalEmitter<'_>) -> zbus::Result<()> {
        if changed {
            Self::history_changed(emitter).await?;
        }
        Ok(())
    }
}

pub async fn trim(connection: &Connection) -> Result<(), Error> {
    let iface = connection
        .object_server()
        .interface::<_, Daemon>(OBJECT_PATH)
        .await?;
    let removed = iface.get().await.with_storage(Storage::trim).await?;
    Daemon::notify_if(removed > 0, iface.signal_emitter()).await?;
    Ok(())
}

pub(super) fn lock(storage: &Mutex<Storage>) -> MutexGuard<'_, Storage> {
    storage.lock().unwrap_or_else(PoisonError::into_inner)
}
