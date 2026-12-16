//! Handle cache abstraction and thread-safe in-memory TTL cache (`SPEC.md` §4).

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{Duration, Instant};

pub use linkxtr_links::cache::build_cache_key;

use crate::error::BioPageError;
use crate::models::CachedBioPage;

/// Contract for caching resolved [`CachedBioPage`] entries by handle / tenant key.
pub trait BioPageCache: Send + Sync {
    /// Retrieves a cached bio page entry if present and not expired.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Cache`] if the underlying cache backend fails.
    fn get(&self, key: &str) -> Result<Option<CachedBioPage>, BioPageError>;

    /// Stores a [`CachedBioPage`] entry with the requested `ttl`.
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Cache`] if the underlying cache backend fails.
    fn put(&self, key: &str, page: CachedBioPage, ttl: Duration) -> Result<(), BioPageError>;

    /// Removes a cached entry by key (no-op if missing).
    ///
    /// # Errors
    ///
    /// Returns [`BioPageError::Cache`] if the underlying cache backend fails.
    fn forget(&self, key: &str) -> Result<(), BioPageError>;
}

#[derive(Debug, Clone)]
struct CacheEntry {
    value: CachedBioPage,
    expires_at: Instant,
}

/// Thread-safe in-memory TTL cache backed by [`RwLock<HashMap<..>>`].
#[derive(Debug, Default)]
pub struct InMemoryBioPageCache {
    entries: RwLock<HashMap<String, CacheEntry>>,
}

impl InMemoryBioPageCache {
    /// Creates an empty in-memory bio page cache.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

impl BioPageCache for InMemoryBioPageCache {
    fn get(&self, key: &str) -> Result<Option<CachedBioPage>, BioPageError> {
        let now = Instant::now();
        let guard = self
            .entries
            .read()
            .map_err(|err| BioPageError::Cache(format!("cache read lock poisoned: {err}")))?;

        let Some(entry) = guard.get(key) else {
            return Ok(None);
        };

        if entry.expires_at > now {
            return Ok(Some(entry.value.clone()));
        }

        drop(guard);
        let mut write_guard = self
            .entries
            .write()
            .map_err(|err| BioPageError::Cache(format!("cache write lock poisoned: {err}")))?;
        if let Some(entry) = write_guard.get(key)
            && entry.expires_at <= now
        {
            write_guard.remove(key);
        }
        Ok(None)
    }

    fn put(&self, key: &str, page: CachedBioPage, ttl: Duration) -> Result<(), BioPageError> {
        if ttl.is_zero() {
            return self.forget(key);
        }

        let entry = CacheEntry {
            value: page,
            expires_at: Instant::now() + ttl,
        };
        let mut guard = self
            .entries
            .write()
            .map_err(|err| BioPageError::Cache(format!("cache write lock poisoned: {err}")))?;
        guard.insert(key.to_owned(), entry);
        Ok(())
    }

    fn forget(&self, key: &str) -> Result<(), BioPageError> {
        let mut guard = self
            .entries
            .write()
            .map_err(|err| BioPageError::Cache(format!("cache write lock poisoned: {err}")))?;
        guard.remove(key);
        Ok(())
    }
}

/// Disabled cache implementation that never stores entries.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullBioPageCache;

impl BioPageCache for NullBioPageCache {
    fn get(&self, _key: &str) -> Result<Option<CachedBioPage>, BioPageError> {
        Ok(None)
    }

    fn put(&self, _key: &str, _page: CachedBioPage, _ttl: Duration) -> Result<(), BioPageError> {
        Ok(())
    }

    fn forget(&self, _key: &str) -> Result<(), BioPageError> {
        Ok(())
    }
}
