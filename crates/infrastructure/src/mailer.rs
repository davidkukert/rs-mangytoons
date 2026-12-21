//! Outgoing e-mail. Development writes messages to files; tests capture them
//! in memory. Message bodies may contain secrets (reset links) and are never
//! written to logs.

use std::{path::PathBuf, sync::Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub body: String,
}

#[async_trait::async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, email: Email) -> Result<(), String>;
}

/// Writes each message to `<dir>/<timestamp>-<n>.txt` (development only).
pub struct FileMailer {
    dir: PathBuf,
}

impl FileMailer {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }
}

#[async_trait::async_trait]
impl Mailer for FileMailer {
    async fn send(&self, email: Email) -> Result<(), String> {
        tokio::fs::create_dir_all(&self.dir)
            .await
            .map_err(|e| e.to_string())?;
        let name = format!(
            "{}-{}.txt",
            chrono::Utc::now().format("%Y%m%dT%H%M%S%.6f"),
            uuid::Uuid::now_v7()
        );
        let content = format!(
            "To: {}\nSubject: {}\n\n{}\n",
            email.to, email.subject, email.body
        );
        tokio::fs::write(self.dir.join(&name), content)
            .await
            .map_err(|e| e.to_string())?;
        tracing::info!(file = %name, "e-mail written to outbox");
        Ok(())
    }
}

/// Drops every message (used when no delivery channel is configured).
pub struct NoopMailer;

#[async_trait::async_trait]
impl Mailer for NoopMailer {
    async fn send(&self, _email: Email) -> Result<(), String> {
        tracing::warn!("e-mail delivery is disabled (MAILER=disabled); message dropped");
        Ok(())
    }
}

/// Keeps messages in memory (tests).
#[derive(Default)]
pub struct MemoryMailer {
    sent: Mutex<Vec<Email>>,
}

impl MemoryMailer {
    pub fn sent(&self) -> Vec<Email> {
        self.sent.lock().map(|v| v.clone()).unwrap_or_default()
    }
}

#[async_trait::async_trait]
impl Mailer for MemoryMailer {
    async fn send(&self, email: Email) -> Result<(), String> {
        self.sent.lock().map_err(|e| e.to_string())?.push(email);
        Ok(())
    }
}
