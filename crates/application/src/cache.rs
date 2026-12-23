//! Small in-process caches for hot, rarely changing public data.
//!
//! Only data that is identical for every visitor is cached (no per-user or
//! permission-dependent results, no signed URLs). Writes through the
//! application invalidate the local entry immediately; other API instances
//! converge within the TTL (see docs/operations/performance.md).

use std::{
    collections::HashMap,
    hash::Hash,
    sync::{Arc, RwLock},
    time::{Duration, Instant},
};

/// Time-bounded key/value cache.
pub struct TtlCache<K, V> {
    ttl: Duration,
    entries: RwLock<HashMap<K, (Instant, Arc<V>)>>,
}

/// More than this and what expired is thrown away.
const CROWDED: usize = 500;

impl<K: Eq + Hash, V> TtlCache<K, V> {
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: RwLock::new(HashMap::new()),
        }
    }

    pub fn get(&self, key: K) -> Option<Arc<V>> {
        let map = self.entries.read().unwrap_or_else(|p| p.into_inner());
        map.get(&key)
            .filter(|(at, _)| at.elapsed() < self.ttl)
            .map(|(_, v)| v.clone())
    }

    pub fn put(&self, key: K, value: V) -> Arc<V> {
        let value = Arc::new(value);
        let mut map = self.entries.write().unwrap_or_else(|p| p.into_inner());
        if map.len() >= CROWDED {
            map.retain(|_, (at, _)| at.elapsed() < self.ttl);
        }
        map.insert(key, (Instant::now(), value.clone()));
        value
    }

    pub fn invalidate(&self, key: K) {
        self.entries
            .write()
            .unwrap_or_else(|p| p.into_inner())
            .remove(&key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expires_and_invalidates() {
        let cache = TtlCache::new(Duration::from_millis(30));
        cache.put(1, "a");
        assert_eq!(cache.get(1).as_deref(), Some(&"a"));
        cache.invalidate(1);
        assert!(cache.get(1).is_none());
        cache.put(1, "b");
        std::thread::sleep(Duration::from_millis(40));
        assert!(cache.get(1).is_none(), "entry past its TTL is ignored");
    }
}
