// SPDX-License-Identifier: GPL-3.0-or-later

mod convert;
mod error;
#[cfg(test)]
mod tests;
mod thumbnails;

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use zbus::object_server::SignalEmitter;
use zbus::{Connection, fdo, interface};

use crate::storage::{self, Storage};
use convert::{Details, Summary, to_details, to_summaries};
pub use error::Error;
pub use thumbnails::make_missing as make_missing_thumbnails;

pub const BUS_NAME: &str = "org.winclip.Daemon";
pub const OBJECT_PATH: &str = "/org/winclip/Daemon1";

pub struct Daemon {
    storage: Arc<Mutex<Storage>>,
}

impl Daemon {
    #[must_use]
    pub fn new(storage: Storage) -> Self {
        Self {
            storage: Arc::new(Mutex::new(storage)),
        }
    }

    async fn with_storage<T, F>(&self, work: F) -> Result<T, Error>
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

    async fn notify_if(changed: bool, emitter: &SignalEmitter<'_>) -> zbus::Result<()> {
        if changed {
            Self::history_changed(emitter).await?;
        }
        Ok(())
    }
}

#[interface(name = "org.winclip.Daemon1", spawn = false)]
impl Daemon {
    async fn add_item(
        &self,
        text: String,
        html: String,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<u64, Error> {
        let id = self
            .with_storage(move |s| s.add_item(&text, Some(&html)))
            .await?;
        Self::history_changed(&emitter).await?;
        Ok(id)
    }

    async fn add_files(
        &self,
        uris: Vec<String>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<u64, Error> {
        let id = self.with_storage(move |s| s.add_files(&uris)).await?;
        Self::history_changed(&emitter).await?;
        Ok(id)
    }

    async fn add_image(
        &self,
        png: Vec<u8>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<u64, Error> {
        let (added, png) = self
            .with_storage(move |s| s.add_image(&png).map(|added| (added, png)))
            .await?;
        Self::history_changed(&emitter).await?;
        if added.needs_thumbnail {
            thumbnails::spawn(
                Arc::clone(&self.storage),
                vec![thumbnails::Picture::Data(png)],
                emitter.into_owned(),
            );
        }
        Ok(added.id)
    }

    async fn list_items(&self, limit: u32) -> Result<Vec<Details>, Error> {
        let items = self.with_storage(move |s| s.list_items(limit)).await?;
        Ok(items.into_iter().map(to_details).collect())
    }

    async fn get_history(&self, limit: u32) -> Result<Vec<Summary>, Error> {
        let items = self.with_storage(move |s| s.get_history(limit)).await?;
        Ok(to_summaries(items))
    }

    async fn get_item(&self, id: u64) -> Result<(String, String), Error> {
        let item = self.with_storage(move |s| s.get_item(id)).await?;
        Ok((item.text, item.html.unwrap_or_default()))
    }

    async fn delete_item(
        &self,
        id: u64,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<(), Error> {
        self.with_storage(move |s| s.delete_item(id)).await?;
        Self::history_changed(&emitter).await?;
        Ok(())
    }

    async fn clear_history(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<(), Error> {
        let removed = self.with_storage(Storage::clear_history).await?;
        Self::notify_if(removed > 0, &emitter).await?;
        Ok(())
    }

    async fn pin_item(
        &self,
        id: u64,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<(), Error> {
        let changed = self.with_storage(move |s| s.pin_item(id)).await?;
        Self::notify_if(changed, &emitter).await?;
        Ok(())
    }

    async fn unpin_item(
        &self,
        id: u64,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> Result<(), Error> {
        let changed = self.with_storage(move |s| s.unpin_item(id)).await?;
        Self::notify_if(changed, &emitter).await?;
        Ok(())
    }

    async fn get_pinned_ids(&self) -> Result<Vec<u64>, Error> {
        self.with_storage(|s| s.pinned_ids()).await
    }

    async fn search(&self, query: String, limit: u32) -> Result<Vec<Summary>, Error> {
        let items = self.with_storage(move |s| s.search(&query, limit)).await?;
        Ok(to_summaries(items))
    }

    #[zbus(signal)]
    async fn history_changed(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(property)]
    async fn max_items(&self) -> fdo::Result<u32> {
        Ok(self.with_storage(|s| s.max_items()).await?)
    }

    #[zbus(property)]
    async fn set_max_items(
        &self,
        value: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let removed = self.with_storage(move |s| s.set_max_items(value)).await?;
        Ok(Self::notify_if(removed > 0, &emitter).await?)
    }

    #[zbus(property)]
    async fn max_age_days(&self) -> fdo::Result<u32> {
        Ok(self.with_storage(|s| s.max_age_days()).await?)
    }

    #[zbus(property)]
    async fn set_max_age_days(
        &self,
        value: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let removed = self
            .with_storage(move |s| s.set_max_age_days(value))
            .await?;
        Ok(Self::notify_if(removed > 0, &emitter).await?)
    }

    #[zbus(property)]
    async fn max_item_bytes(&self) -> fdo::Result<u32> {
        Ok(self.with_storage(|s| s.max_item_bytes()).await?)
    }

    #[zbus(property)]
    async fn set_max_item_bytes(
        &self,
        value: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let removed = self
            .with_storage(move |s| s.set_max_item_bytes(value))
            .await?;
        Ok(Self::notify_if(removed > 0, &emitter).await?)
    }

    #[zbus(property)]
    async fn max_image_bytes(&self) -> fdo::Result<u32> {
        Ok(self.with_storage(|s| s.max_image_bytes()).await?)
    }

    #[zbus(property)]
    async fn set_max_image_bytes(
        &self,
        value: u32,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) -> fdo::Result<()> {
        let removed = self
            .with_storage(move |s| s.set_max_image_bytes(value))
            .await?;
        Ok(Self::notify_if(removed > 0, &emitter).await?)
    }

    #[zbus(property)]
    #[expect(clippy::unused_self, reason = "zbus properties take &self")]
    fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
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

fn lock(storage: &Mutex<Storage>) -> MutexGuard<'_, Storage> {
    storage.lock().unwrap_or_else(PoisonError::into_inner)
}
