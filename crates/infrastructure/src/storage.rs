//! Object storage for media. The S3 implementation signs requests with
//! SigV4 (rusty-s3) and performs I/O with reqwest; the memory implementation
//! is used by tests.

use std::{collections::HashMap, sync::Mutex, time::Duration};

use reqwest::Url;
use rusty_s3::{Bucket, Credentials, S3Action, UrlStyle};

#[async_trait::async_trait]
pub trait ObjectStorage: Send + Sync {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), String>;
    async fn delete(&self, key: &str) -> Result<(), String>;
    /// Reads a stored object (maintenance tasks; not used to serve media).
    async fn get(&self, key: &str) -> Result<Vec<u8>, String>;
    /// Temporary read URL valid for at least `ttl`.
    fn presign_get(&self, key: &str, ttl: Duration) -> String;
    async fn is_healthy(&self) -> bool;
    /// Creates the bucket if missing (development convenience).
    async fn ensure_bucket(&self) -> Result<(), String>;
}

#[derive(Debug, Clone)]
pub struct S3Config {
    pub endpoint: String,
    /// Endpoint used in URLs handed to browsers (defaults to `endpoint`).
    pub public_endpoint: Option<String>,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
}

pub struct S3Storage {
    bucket: Bucket,
    public_bucket: Bucket,
    credentials: Credentials,
    http: reqwest::Client,
}

impl S3Storage {
    pub fn new(cfg: &S3Config) -> Result<Self, String> {
        let make = |endpoint: &str| -> Result<Bucket, String> {
            let url: Url = endpoint
                .parse()
                .map_err(|e| format!("invalid S3 endpoint: {e}"))?;
            Bucket::new(url, UrlStyle::Path, cfg.bucket.clone(), cfg.region.clone())
                .map_err(|e| e.to_string())
        };
        Ok(Self {
            bucket: make(&cfg.endpoint)?,
            public_bucket: make(cfg.public_endpoint.as_deref().unwrap_or(&cfg.endpoint))?,
            credentials: Credentials::new(cfg.access_key.clone(), cfg.secret_key.clone()),
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(60))
                .build()
                .map_err(|e| e.to_string())?,
        })
    }

    const SIGN_TTL: Duration = Duration::from_secs(60);
}

/// Signing time rounded down to a window so that repeated requests for the
/// same object yield identical (cacheable) URLs within that window.
fn bucketed_now(window: Duration) -> jiff::Timestamp {
    let now = jiff::Timestamp::now().as_second();
    let w = window.as_secs().max(1) as i64;
    jiff::Timestamp::from_second(now - now.rem_euclid(w)).unwrap_or_else(|_| jiff::Timestamp::now())
}

#[async_trait::async_trait]
impl ObjectStorage for S3Storage {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), String> {
        let url = self
            .bucket
            .put_object(Some(&self.credentials), key)
            .sign(Self::SIGN_TTL);
        let res = self
            .http
            .put(url)
            .header("content-type", content_type)
            .body(bytes)
            .send()
            .await
            .map_err(|e| format!("storage put failed: {e}"))?;
        if !res.status().is_success() {
            return Err(format!("storage put returned {}", res.status()));
        }
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        let url = self
            .bucket
            .get_object(Some(&self.credentials), key)
            .sign(Self::SIGN_TTL);
        let res = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| format!("storage get failed: {e}"))?;
        if !res.status().is_success() {
            return Err(format!("storage get returned {}", res.status()));
        }
        res.bytes()
            .await
            .map(|b| b.to_vec())
            .map_err(|e| format!("storage get failed: {e}"))
    }

    async fn delete(&self, key: &str) -> Result<(), String> {
        let url = self
            .bucket
            .delete_object(Some(&self.credentials), key)
            .sign(Self::SIGN_TTL);
        let res = self
            .http
            .delete(url)
            .send()
            .await
            .map_err(|e| format!("storage delete failed: {e}"))?;
        if !(res.status().is_success() || res.status().as_u16() == 404) {
            return Err(format!("storage delete returned {}", res.status()));
        }
        Ok(())
    }

    fn presign_get(&self, key: &str, ttl: Duration) -> String {
        // Sign at the start of a window of ttl/2 and stay valid for 1.5*ttl:
        // URLs are stable for ttl/2 and always valid for at least `ttl`.
        let window = ttl / 2;
        let at = bucketed_now(window);
        self.public_bucket
            .get_object(Some(&self.credentials), key)
            .sign_with_time(ttl + window, &at)
            .to_string()
    }

    async fn is_healthy(&self) -> bool {
        let url = self
            .bucket
            .head_bucket(Some(&self.credentials))
            .sign(Self::SIGN_TTL);
        matches!(self.http.head(url).send().await, Ok(r) if r.status().is_success())
    }

    async fn ensure_bucket(&self) -> Result<(), String> {
        if self.is_healthy().await {
            return Ok(());
        }
        let url = self
            .bucket
            .create_bucket(&self.credentials)
            .sign(Self::SIGN_TTL);
        let res = self
            .http
            .put(url)
            .send()
            .await
            .map_err(|e| format!("create bucket failed: {e}"))?;
        if res.status().is_success() || res.status().as_u16() == 409 {
            tracing::info!(bucket = self.bucket.name(), "storage bucket ready");
            Ok(())
        } else {
            Err(format!("create bucket returned {}", res.status()))
        }
    }
}

/// In-memory storage for tests.
#[derive(Default)]
pub struct MemoryStorage {
    objects: Mutex<HashMap<String, (Vec<u8>, String)>>,
}

impl MemoryStorage {
    pub fn get(&self, key: &str) -> Option<(Vec<u8>, String)> {
        self.objects.lock().ok()?.get(key).cloned()
    }
    pub fn len(&self) -> usize {
        self.objects.lock().map(|m| m.len()).unwrap_or(0)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait::async_trait]
impl ObjectStorage for MemoryStorage {
    async fn put(&self, key: &str, bytes: Vec<u8>, content_type: &str) -> Result<(), String> {
        self.objects
            .lock()
            .map_err(|e| e.to_string())?
            .insert(key.into(), (bytes, content_type.into()));
        Ok(())
    }
    async fn delete(&self, key: &str) -> Result<(), String> {
        self.objects.lock().map_err(|e| e.to_string())?.remove(key);
        Ok(())
    }
    async fn get(&self, key: &str) -> Result<Vec<u8>, String> {
        MemoryStorage::get(self, key)
            .map(|(bytes, _)| bytes)
            .ok_or_else(|| format!("no object {key}"))
    }
    fn presign_get(&self, key: &str, ttl: Duration) -> String {
        format!("memory://media/{key}?expires_in={}", ttl.as_secs())
    }
    async fn is_healthy(&self) -> bool {
        true
    }
    async fn ensure_bucket(&self) -> Result<(), String> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn storage() -> S3Storage {
        S3Storage::new(&S3Config {
            endpoint: "http://127.0.0.1:9000".into(),
            public_endpoint: Some("https://cdn.example.com".into()),
            region: "us-east-1".into(),
            bucket: "media".into(),
            access_key: "AKIDEXAMPLE".into(),
            secret_key: "secret".into(),
        })
        .unwrap()
    }

    #[test]
    fn presigned_urls_are_stable_within_a_window_and_public() {
        let s = storage();
        let a = s.presign_get("works/1/cover/a.png", Duration::from_secs(3600));
        let b = s.presign_get("works/1/cover/a.png", Duration::from_secs(3600));
        assert_eq!(a, b);
        assert!(a.starts_with("https://cdn.example.com/media/works/1/cover/a.png?"));
        assert!(a.contains("X-Amz-Signature="));
        assert!(!a.contains("secret"));
    }
}
