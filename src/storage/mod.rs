//! Where artifact bytes live.
//!
//! The disk driver is the answer for one instance. An object store would be the answer
//! for several, and nothing above this module has to know which one it is.

mod disk;
mod memory;

use std::io;
use std::sync::LazyLock;

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::TryStreamExt;
use futures_util::stream::BoxStream;
use regex::Regex;
use sha2::{Digest, Sha256};

pub use disk::DiskStorage;
pub use memory::MemoryStorage;

use crate::error::Error;
use crate::util::digest::hex;
use crate::util::ids::ulid;

/// Bytes on their way in or out.
pub type ByteStream = BoxStream<'static, io::Result<Bytes>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredObject {
    pub key: String,
    pub size_bytes: u64,
    /// Lower-case hex.
    pub sha256: String,
}

#[derive(Debug)]
pub enum StorageError {
    /// The source passed its byte limit. Nothing of it is kept.
    TooLarge {
        max_bytes: u64,
    },
    Io(io::Error),
}

impl From<io::Error> for StorageError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<StorageError> for Error {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::TooLarge { max_bytes } => {
                Self::internal(format!("The object is larger than {max_bytes} bytes."))
            }
            StorageError::Io(error) => Self::internal(error),
        }
    }
}

#[async_trait]
pub trait Storage: Send + Sync {
    async fn put(&self, bytes: Bytes) -> Result<StoredObject, StorageError>;

    /// Stores a stream without holding it in memory, refusing it past `max_bytes`.
    async fn put_stream(&self, source: ByteStream, max_bytes: u64) -> Result<StoredObject, StorageError>;

    async fn open(&self, key: &str) -> Result<ByteStream, StorageError>;

    async fn size(&self, key: &str) -> Result<u64, StorageError>;

    /// Deletes an object. One that is not there is not an error.
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
}

/// Reads a stored object back into memory.
pub async fn read_object(storage: &dyn Storage, key: &str) -> Result<Vec<u8>, StorageError> {
    let chunks: Vec<Bytes> = storage.open(key).await?.try_collect().await?;
    Ok(chunks.concat())
}

/// A ULID, sharded two levels deep so a directory never holds millions of files.
///
/// Nothing from user input goes into it. That is the whole defence against path
/// traversal: no file name is cleaned into a path, because no path was made from one.
fn generate_key() -> String {
    let id = ulid();
    format!("{}/{}/{id}", &id[..2], &id[2..4])
}

fn is_key(key: &str) -> bool {
    static KEY: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^[0-9A-HJKMNP-TV-Z]{2}/[0-9A-HJKMNP-TV-Z]{2}/[0-9A-HJKMNP-TV-Z]{26}$").expect("a valid pattern")
    });
    KEY.is_match(key)
}

/// Counts and hashes the bytes that pass, failing once they pass `max_bytes`.
struct Meter {
    max_bytes: u64,
    size: u64,
    hash: Sha256,
}

impl Meter {
    fn new(max_bytes: u64) -> Self {
        Self { max_bytes, size: 0, hash: Sha256::new() }
    }

    fn count(&mut self, chunk: &[u8]) -> Result<(), StorageError> {
        self.size += chunk.len() as u64;
        if self.size > self.max_bytes {
            return Err(StorageError::TooLarge { max_bytes: self.max_bytes });
        }
        self.hash.update(chunk);
        Ok(())
    }

    fn finish(self, key: String) -> StoredObject {
        StoredObject { key, size_bytes: self.size, sha256: hex(&self.hash.finalize()) }
    }
}

#[cfg(test)]
mod tests {
    use futures_util::{StreamExt, stream};

    use super::*;

    fn source(chunks: &[&'static str]) -> ByteStream {
        stream::iter(chunks.iter().map(|chunk| Ok(Bytes::from(*chunk))).collect::<Vec<_>>()).boxed()
    }

    async fn keeps_what_it_is_given(storage: &dyn Storage) {
        let put = storage.put(Bytes::from("hello")).await.unwrap();
        let streamed = storage.put_stream(source(&["hel", "lo"]), 5).await.unwrap();
        assert!(is_key(&put.key));
        assert_eq!((put.size_bytes, &put.sha256), (streamed.size_bytes, &streamed.sha256));
        assert_eq!(read_object(storage, &streamed.key).await.unwrap(), b"hello");
        assert_eq!(storage.size(&put.key).await.unwrap(), 5);
        storage.delete(&put.key).await.unwrap();
        storage.delete(&put.key).await.unwrap();
        assert!(storage.open(&put.key).await.is_err());
        let refused = storage.put_stream(source(&["hel", "lo!"]), 5).await.unwrap_err();
        assert!(matches!(refused, StorageError::TooLarge { max_bytes: 5 }));
    }

    #[tokio::test]
    async fn both_drivers_keep_what_they_are_given() {
        keeps_what_it_is_given(&MemoryStorage::default()).await;
        let directory = tempfile::tempdir().unwrap();
        keeps_what_it_is_given(&DiskStorage::new(directory.path())).await;
    }

    #[tokio::test]
    async fn leaves_no_file_of_a_refused_stream_and_no_way_out_of_the_root() {
        let directory = tempfile::tempdir().unwrap();
        let storage = DiskStorage::new(directory.path());
        assert!(storage.put_stream(source(&["too long"]), 1).await.is_err());
        let first = std::fs::read_dir(directory.path()).unwrap().next().unwrap().unwrap().path();
        let second = std::fs::read_dir(first).unwrap().next().unwrap().unwrap().path();
        assert_eq!(std::fs::read_dir(second).unwrap().count(), 0);
        for key in ["../../etc/passwd", "01/AR/../../x", ""] {
            assert!(storage.open(key).await.is_err());
        }
    }
}
