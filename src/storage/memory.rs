//! Objects in memory, for tests that do not want a directory.

use std::collections::HashMap;
use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use bytes::{Bytes, BytesMut};
use futures_util::{StreamExt, TryStreamExt, stream};

use super::{ByteStream, Meter, Storage, StorageError, StoredObject, generate_key};

#[derive(Default)]
pub struct MemoryStorage(Mutex<HashMap<String, Bytes>>);

impl MemoryStorage {
    fn objects(&self) -> MutexGuard<'_, HashMap<String, Bytes>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How many objects there are.
    pub fn count(&self) -> usize {
        self.objects().len()
    }

    fn find(&self, key: &str) -> Result<Bytes, StorageError> {
        let missing = || io::Error::new(io::ErrorKind::NotFound, format!("No such object: {key}"));
        Ok(self.objects().get(key).cloned().ok_or_else(missing)?)
    }
}

#[async_trait]
impl Storage for MemoryStorage {
    async fn put(&self, bytes: Bytes) -> Result<StoredObject, StorageError> {
        self.put_stream(stream::iter([Ok(bytes)]).boxed(), u64::MAX).await
    }

    async fn put_stream(&self, mut source: ByteStream, max_bytes: u64) -> Result<StoredObject, StorageError> {
        let mut meter = Meter::new(max_bytes);
        let mut bytes = BytesMut::new();
        while let Some(chunk) = source.try_next().await? {
            meter.count(&chunk)?;
            bytes.extend_from_slice(&chunk);
        }
        let key = generate_key();
        self.objects().insert(key.clone(), bytes.freeze());
        Ok(meter.finish(key))
    }

    async fn open(&self, key: &str) -> Result<ByteStream, StorageError> {
        Ok(stream::iter([Ok(self.find(key)?)]).boxed())
    }

    async fn size(&self, key: &str) -> Result<u64, StorageError> {
        Ok(self.find(key)?.len() as u64)
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        self.objects().remove(key);
        Ok(())
    }
}
