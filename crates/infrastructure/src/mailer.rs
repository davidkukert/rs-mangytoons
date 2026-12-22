//! Outgoing e-mail. Development writes messages to files; tests capture them
//! in memory. Message bodies may contain secrets (reset links) and are never
//! written to logs.

use std::{path::PathBuf, sync::Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub body: String,
    /// Page that stops messages like this one (`List-Unsubscribe`).
    pub unsubscribe: Option<String>,
}

impl Email {
    pub fn new(to: String, subject: &str, body: String) -> Self {
        Self {
            to,
            subject: subject.into(),
            body,
            unsubscribe: None,
        }
    }
}

/// Mail programs offer a button for it.
#[derive(Clone)]
struct ListUnsubscribe(String);

impl lettre::message::header::Header for ListUnsubscribe {
    fn name() -> lettre::message::header::HeaderName {
        lettre::message::header::HeaderName::new_from_ascii_str("List-Unsubscribe")
    }
    fn parse(s: &str) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        Ok(Self(s.into()))
    }
    fn display(&self) -> lettre::message::header::HeaderValue {
        lettre::message::header::HeaderValue::new(Self::name(), format!("<{}>", self.0))
    }
}

#[async_trait::async_trait]
pub trait Mailer: Send + Sync {
    /// Whether messages go anywhere.
    fn available(&self) -> bool {
        true
    }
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

/// SMTP settings (production). The password is never logged.
#[derive(Clone)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    /// `starttls` (port 587), `tls` (implicit TLS, port 465) or `none`
    /// (local relays only).
    pub security: SmtpSecurity,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpSecurity {
    StartTls,
    Tls,
    None,
}

impl std::fmt::Debug for SmtpSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SmtpSettings")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("security", &self.security)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "<redacted>"))
            .field("from", &self.from)
            .finish()
    }
}

/// Whether `value` is a sender such as `Name <user@example.com>` or `user@example.com`.
pub fn is_valid_mailbox(value: &str) -> bool {
    value.parse::<lettre::message::Mailbox>().is_ok()
}

/// Delivers messages through an SMTP server (pooled connections, TLS via rustls).
pub struct SmtpMailer {
    transport: lettre::AsyncSmtpTransport<lettre::Tokio1Executor>,
    from: lettre::message::Mailbox,
}

impl SmtpMailer {
    pub fn new(settings: &SmtpSettings) -> Result<Self, String> {
        use lettre::transport::smtp::authentication::Credentials;
        use lettre::{AsyncSmtpTransport, Tokio1Executor};
        let from = settings
            .from
            .parse()
            .map_err(|e| format!("invalid sender address: {e}"))?;
        let builder = match settings.security {
            SmtpSecurity::StartTls => {
                AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&settings.host)
                    .map_err(|e| e.to_string())?
            }
            SmtpSecurity::Tls => AsyncSmtpTransport::<Tokio1Executor>::relay(&settings.host)
                .map_err(|e| e.to_string())?,
            SmtpSecurity::None => {
                AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.host)
            }
        };
        let mut builder = builder
            .port(settings.port)
            .timeout(Some(std::time::Duration::from_secs(15)));
        if let (Some(user), Some(pass)) = (&settings.username, &settings.password) {
            builder = builder.credentials(Credentials::new(user.clone(), pass.clone()));
        }
        Ok(Self {
            transport: builder.build(),
            from,
        })
    }
}

#[async_trait::async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, email: Email) -> Result<(), String> {
        use lettre::AsyncTransport;
        let mut builder = lettre::Message::builder()
            .from(self.from.clone())
            .to(email
                .to
                .parse()
                .map_err(|e| format!("invalid recipient: {e}"))?)
            .subject(email.subject)
            .header(lettre::message::header::ContentType::TEXT_PLAIN);
        if let Some(url) = email.unsubscribe {
            builder = builder.header(ListUnsubscribe(url));
        }
        let message = builder.body(email.body).map_err(|e| e.to_string())?;
        // errors carry the server response, never the message body
        self.transport
            .send(message)
            .await
            .map(|_| ())
            .map_err(|e| format!("smtp delivery failed: {e}"))
    }
}

/// Drops every message (used when no delivery channel is configured).
pub struct NoopMailer;

#[async_trait::async_trait]
impl Mailer for NoopMailer {
    fn available(&self) -> bool {
        false
    }
    async fn send(&self, _email: Email) -> Result<(), String> {
        tracing::warn!("e-mail delivery is disabled (MAILER=disabled); message dropped");
        Ok(())
    }
}

/// Keeps messages in memory (tests).
#[derive(Default)]
pub struct MemoryMailer {
    sent: Mutex<Vec<Email>>,
    fail: Mutex<Option<String>>,
}

impl MemoryMailer {
    pub fn sent(&self) -> Vec<Email> {
        self.sent.lock().map(|v| v.clone()).unwrap_or_default()
    }
    pub fn fail_with(&self, error: Option<&str>) {
        if let Ok(mut f) = self.fail.lock() {
            *f = error.map(String::from);
        }
    }
}

#[async_trait::async_trait]
impl Mailer for MemoryMailer {
    async fn send(&self, email: Email) -> Result<(), String> {
        if let Some(e) = self.fail.lock().ok().and_then(|f| f.clone()) {
            return Err(e);
        }
        self.sent.lock().map_err(|e| e.to_string())?.push(email);
        Ok(())
    }
}
