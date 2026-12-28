//! Configuration loaded from environment variables and validated at startup.

use std::{env, net::SocketAddr, str::FromStr};

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("missing required environment variable {0}")]
    Missing(&'static str),
    #[error("invalid value for {name}: {reason}")]
    Invalid { name: &'static str, reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Staging,
    Production,
}

impl AppEnv {
    pub fn is_production(self) -> bool {
        self == AppEnv::Production
    }
    pub fn as_str(self) -> &'static str {
        match self {
            AppEnv::Development => "development",
            AppEnv::Staging => "staging",
            AppEnv::Production => "production",
        }
    }
}

impl FromStr for AppEnv {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "development" | "dev" | "local" => Ok(Self::Development),
            "staging" => Ok(Self::Staging),
            "production" | "prod" => Ok(Self::Production),
            other => Err(format!("unknown environment '{other}'")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailerKind {
    /// Writes messages to MAIL_OUTBOX_DIR (development).
    File,
    /// Drops messages (no delivery channel configured).
    Disabled,
    /// Delivers through an SMTP server (SMTP_* variables).
    Smtp,
}

impl FromStr for MailerKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "file" => Ok(Self::File),
            "disabled" | "none" => Ok(Self::Disabled),
            "smtp" => Ok(Self::Smtp),
            other => Err(format!("unknown mailer '{other}' (use file|smtp|disabled)")),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Config {
    pub app_env: AppEnv,
    pub bind_addr: SocketAddr,
    pub cors_allowed_origins: Vec<String>,
    pub database_url: String,
    pub database_max_connections: u32,
    pub graphql_introspection: bool,
    pub trust_proxy: bool,
    pub access_token_ttl_secs: u64,
    pub refresh_token_ttl_secs: u64,
    pub password_reset_ttl_secs: u64,
    pub mailer: MailerKind,
    /// Present when `mailer` is [`MailerKind::Smtp`].
    pub smtp: Option<infrastructure::mailer::SmtpSettings>,
    pub mail_outbox_dir: String,
    /// Without it there are no push messages.
    pub push: Option<PushConfig>,
    /// Without it nobody can turn on the sign-in in two steps.
    pub two_factor_key: Option<Redacted>,
    pub payments: PaymentsConfig,
    pub donations: DonationsConfig,
    /// Made-up works instead of the public catalogs (development).
    pub pretend_work_sources: bool,
    pub reader_public_url: String,
    /// Where the payment provider finds this API.
    pub api_public_url: String,
    pub storage: StorageConfig,
    pub media_url_ttl_secs: u64,
    pub media_max_file_bytes: usize,
    /// How long the images of one upload may take to convert.
    pub upload_convert_secs: u64,
    pub max_upload_request_bytes: usize,
    /// Days an erased image stays in the storage before the API deletes it (0: never).
    pub media_gc_days: i32,
    /// Requests per minute and client IP accepted on `/graphql` (0 disables).
    pub rate_limit_per_minute: u32,
    /// Bearer token required by `/metrics`. Without it the endpoint is only
    /// served outside production.
    pub metrics_token: Option<Redacted>,
}

/// Who takes the payments.
#[derive(Debug, Clone)]
pub enum PaymentsConfig {
    Disabled,
    /// A page of this API that moves no money (development).
    Pretend,
    MercadoPago {
        token: Redacted,
        secret: Redacted,
    },
}

/// Who takes the donations.
#[derive(Debug, Clone)]
pub enum DonationsConfig {
    Disabled,
    /// As in [`PaymentsConfig::Pretend`].
    Pretend,
    LivePix {
        client_id: String,
        client_secret: Redacted,
    },
}

/// The key that signs push messages and who the services can talk to.
#[derive(Debug, Clone)]
pub struct PushConfig {
    pub private_key: Redacted,
    pub contact: String,
}

/// A secret value whose `Debug` output never shows the content.
#[derive(Clone, PartialEq, Eq)]
pub struct Redacted(pub String);

impl std::fmt::Debug for Redacted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("<redacted>")
    }
}

/// S3-compatible object storage. The secret key is never logged.
#[derive(Clone)]
pub struct StorageConfig {
    pub endpoint: String,
    pub public_endpoint: Option<String>,
    pub region: String,
    pub bucket: String,
    pub access_key: String,
    pub secret_key: String,
    /// Create the bucket at startup when missing (never in production).
    pub auto_create_bucket: bool,
}

impl std::fmt::Debug for StorageConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StorageConfig")
            .field("endpoint", &self.endpoint)
            .field("public_endpoint", &self.public_endpoint)
            .field("region", &self.region)
            .field("bucket", &self.bucket)
            .field("access_key", &"<redacted>")
            .field("secret_key", &"<redacted>")
            .finish()
    }
}

/// Source of configuration values; abstracted so validation can be unit tested.
pub trait Source {
    fn get(&self, key: &str) -> Option<String>;
}

pub struct ProcessEnv;

impl Source for ProcessEnv {
    fn get(&self, key: &str) -> Option<String> {
        env::var(key).ok().filter(|v| !v.trim().is_empty())
    }
}

impl Source for [(&str, &str)] {
    fn get(&self, key: &str) -> Option<String> {
        self.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
            .filter(|v| !v.trim().is_empty())
    }
}

impl<const N: usize> Source for [(&str, &str); N] {
    fn get(&self, key: &str) -> Option<String> {
        Source::get(&self[..], key)
    }
}

impl Source for Vec<(&str, &str)> {
    fn get(&self, key: &str) -> Option<String> {
        Source::get(&self[..], key)
    }
}

pub(crate) fn parse_or<T: FromStr>(
    src: &dyn Source,
    name: &'static str,
    default: T,
) -> Result<T, ConfigError>
where
    T::Err: std::fmt::Display,
{
    match src.get(name) {
        None => Ok(default),
        Some(raw) => raw.trim().parse::<T>().map_err(|e| ConfigError::Invalid {
            name,
            reason: e.to_string(),
        }),
    }
}

pub(crate) fn required(src: &dyn Source, name: &'static str) -> Result<String, ConfigError> {
    src.get(name).ok_or(ConfigError::Missing(name))
}

fn smtp_settings(src: &dyn Source) -> Result<infrastructure::mailer::SmtpSettings, ConfigError> {
    use infrastructure::mailer::{SmtpSecurity, SmtpSettings};
    let security = match parse_or(src, "SMTP_SECURITY", "starttls".to_string())?
        .to_ascii_lowercase()
        .as_str()
    {
        "starttls" => SmtpSecurity::StartTls,
        "tls" => SmtpSecurity::Tls,
        "none" => SmtpSecurity::None,
        _ => {
            return Err(ConfigError::Invalid {
                name: "SMTP_SECURITY",
                reason: "use starttls|tls|none".into(),
            })
        }
    };
    let default_port = match security {
        SmtpSecurity::Tls => 465,
        SmtpSecurity::StartTls => 587,
        SmtpSecurity::None => 25,
    };
    let non_empty = |name| src.get(name).filter(|v| !v.trim().is_empty());
    let username = non_empty("SMTP_USERNAME");
    let password = non_empty("SMTP_PASSWORD");
    if username.is_some() != password.is_some() {
        return Err(ConfigError::Invalid {
            name: "SMTP_PASSWORD",
            reason: "SMTP_USERNAME and SMTP_PASSWORD must be set together".into(),
        });
    }
    let from = required(src, "MAIL_FROM")?;
    if !infrastructure::mailer::is_valid_mailbox(&from) {
        return Err(ConfigError::Invalid {
            name: "MAIL_FROM",
            reason: "must be an address such as \"Mangytoons <no-reply@example.com>\"".into(),
        });
    }
    Ok(SmtpSettings {
        host: required(src, "SMTP_HOST")?,
        port: parse_or(src, "SMTP_PORT", default_port)?,
        security,
        username,
        password,
        from,
    })
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_source(&ProcessEnv)
    }

    pub fn from_source(src: &dyn Source) -> Result<Self, ConfigError> {
        let app_env: AppEnv = parse_or(src, "APP_ENV", AppEnv::Development)?;
        let host: String = parse_or(src, "API_HOST", "127.0.0.1".to_string())?;
        let port: u16 = parse_or(src, "API_PORT", 8787)?;
        let bind_addr = format!("{host}:{port}")
            .parse::<SocketAddr>()
            .map_err(|e| ConfigError::Invalid {
                name: "API_HOST",
                reason: e.to_string(),
            })?;

        let cors_allowed_origins: Vec<String> = src
            .get("CORS_ALLOWED_ORIGINS")
            .unwrap_or_default()
            .split(',')
            .map(|o| o.trim().trim_end_matches('/').to_string())
            .filter(|o| !o.is_empty())
            .collect();
        for origin in &cors_allowed_origins {
            if origin == "*" {
                return Err(ConfigError::Invalid {
                    name: "CORS_ALLOWED_ORIGINS",
                    reason: "wildcard origins are not allowed".into(),
                });
            }
            if !(origin.starts_with("http://") || origin.starts_with("https://")) {
                return Err(ConfigError::Invalid {
                    name: "CORS_ALLOWED_ORIGINS",
                    reason: format!("'{origin}' must start with http:// or https://"),
                });
            }
        }

        let database_url = required(src, "DATABASE_URL")?;
        if !(database_url.starts_with("postgres://") || database_url.starts_with("postgresql://")) {
            return Err(ConfigError::Invalid {
                name: "DATABASE_URL",
                reason: "must be a postgres:// URL".into(),
            });
        }
        let database_max_connections: u32 = parse_or(src, "DATABASE_MAX_CONNECTIONS", 10)?;
        if database_max_connections == 0 {
            return Err(ConfigError::Invalid {
                name: "DATABASE_MAX_CONNECTIONS",
                reason: "must be greater than zero".into(),
            });
        }

        // Introspection is always disabled in production.
        let graphql_introspection =
            parse_or(src, "GRAPHQL_INTROSPECTION", !app_env.is_production())?
                && !app_env.is_production();
        let trust_proxy = parse_or(src, "TRUST_PROXY", false)?;
        let access_token_ttl_secs: u64 = parse_or(src, "ACCESS_TOKEN_TTL_SECONDS", 900)?;
        let refresh_token_ttl_secs: u64 = parse_or(src, "REFRESH_TOKEN_TTL_SECONDS", 30 * 86400)?;
        let password_reset_ttl_secs: u64 = parse_or(src, "PASSWORD_RESET_TTL_SECONDS", 3600)?;
        if !(60..=86400).contains(&access_token_ttl_secs) {
            return Err(ConfigError::Invalid {
                name: "ACCESS_TOKEN_TTL_SECONDS",
                reason: "must be between 60 and 86400".into(),
            });
        }
        if refresh_token_ttl_secs <= access_token_ttl_secs {
            return Err(ConfigError::Invalid {
                name: "REFRESH_TOKEN_TTL_SECONDS",
                reason: "must be greater than ACCESS_TOKEN_TTL_SECONDS".into(),
            });
        }
        let mailer: MailerKind = parse_or(src, "MAILER", MailerKind::File)?;
        if mailer == MailerKind::File && app_env.is_production() {
            return Err(ConfigError::Invalid {
                name: "MAILER",
                reason: "the file mailer is for development only".into(),
            });
        }
        let mail_outbox_dir = parse_or(src, "MAIL_OUTBOX_DIR", ".dev-mail".to_string())?;
        let smtp = if mailer == MailerKind::Smtp {
            Some(smtp_settings(src)?)
        } else {
            None
        };
        let reader_public_url = parse_or(
            src,
            "READER_PUBLIC_URL",
            "http://localhost:3000".to_string(),
        )?;

        let push = match src.get("PUSH_PRIVATE_KEY") {
            None => None,
            Some(key) => {
                let contact = src
                    .get("PUSH_CONTACT")
                    .unwrap_or_else(|| reader_public_url.clone());
                if !(contact.starts_with("mailto:") || contact.starts_with("http")) {
                    return Err(ConfigError::Invalid {
                        name: "PUSH_CONTACT",
                        reason: "must start with mailto: or https://".into(),
                    });
                }
                Some(PushConfig {
                    private_key: Redacted(key.trim().to_string()),
                    contact: contact.trim().to_string(),
                })
            }
        };

        let payments = match src.get("PAYMENTS").as_deref().map(str::trim) {
            None | Some("disabled") => PaymentsConfig::Disabled,
            Some("pretend") if !app_env.is_production() => PaymentsConfig::Pretend,
            Some("mercadopago") => PaymentsConfig::MercadoPago {
                token: Redacted(required(src, "MERCADO_PAGO_ACCESS_TOKEN")?),
                secret: Redacted(required(src, "MERCADO_PAGO_WEBHOOK_SECRET")?),
            },
            Some(_) => {
                return Err(ConfigError::Invalid {
                    name: "PAYMENTS",
                    reason: "use disabled|mercadopago (or pretend, in development)".into(),
                })
            }
        };
        let donations = match src.get("DONATIONS").as_deref().map(str::trim) {
            None | Some("disabled") => DonationsConfig::Disabled,
            Some("pretend") if !app_env.is_production() => DonationsConfig::Pretend,
            Some("livepix") => DonationsConfig::LivePix {
                client_id: required(src, "LIVEPIX_CLIENT_ID")?,
                client_secret: Redacted(required(src, "LIVEPIX_CLIENT_SECRET")?),
            },
            Some(_) => {
                return Err(ConfigError::Invalid {
                    name: "DONATIONS",
                    reason: "use disabled|livepix (or pretend, in development)".into(),
                })
            }
        };
        let pretend_work_sources = match src.get("WORK_SOURCES").as_deref().map(str::trim) {
            None | Some("live") => false,
            Some("pretend") if !app_env.is_production() => true,
            Some(_) => {
                return Err(ConfigError::Invalid {
                    name: "WORK_SOURCES",
                    reason: "use live (or pretend, in development)".into(),
                })
            }
        };
        let api_public_url: String = parse_or(
            src,
            "API_PUBLIC_URL",
            format!("http://localhost:{}", bind_addr.port()),
        )?;

        let endpoint = required(src, "S3_ENDPOINT")?;
        let public_endpoint = src.get("S3_PUBLIC_ENDPOINT");
        for (name, url) in [
            ("S3_ENDPOINT", Some(&endpoint)),
            ("S3_PUBLIC_ENDPOINT", public_endpoint.as_ref()),
        ] {
            if let Some(url) = url {
                if !(url.starts_with("http://") || url.starts_with("https://")) {
                    return Err(ConfigError::Invalid {
                        name,
                        reason: "must be an http(s) URL".into(),
                    });
                }
            }
        }
        let storage = StorageConfig {
            endpoint,
            public_endpoint,
            region: parse_or(src, "S3_REGION", "us-east-1".to_string())?,
            bucket: required(src, "S3_BUCKET")?,
            access_key: required(src, "S3_ACCESS_KEY")?,
            secret_key: required(src, "S3_SECRET_KEY")?,
            auto_create_bucket: parse_or(src, "S3_AUTO_CREATE_BUCKET", !app_env.is_production())?
                && !app_env.is_production(),
        };
        let media_url_ttl_secs: u64 = parse_or(src, "MEDIA_URL_TTL_SECONDS", 3600)?;
        if !(60..=7 * 86400 / 2).contains(&media_url_ttl_secs) {
            return Err(ConfigError::Invalid {
                name: "MEDIA_URL_TTL_SECONDS",
                reason: "must be between 60 and 302400".into(),
            });
        }
        let media_max_file_bytes: usize = parse_or(src, "MEDIA_MAX_FILE_BYTES", 20 * 1024 * 1024)?;
        if !(1024..=100 * 1024 * 1024).contains(&media_max_file_bytes) {
            return Err(ConfigError::Invalid {
                name: "MEDIA_MAX_FILE_BYTES",
                reason: "must be between 1 KiB and 100 MiB".into(),
            });
        }
        let max_upload_request_bytes: usize =
            parse_or(src, "MAX_UPLOAD_REQUEST_BYTES", 256 * 1024 * 1024)?;
        if max_upload_request_bytes < media_max_file_bytes {
            return Err(ConfigError::Invalid {
                name: "MAX_UPLOAD_REQUEST_BYTES",
                reason: "must be at least MEDIA_MAX_FILE_BYTES".into(),
            });
        }
        // the proxy gives up at about 100 s, and what comes after takes some too
        let upload_convert_secs: u64 = parse_or(src, "UPLOAD_CONVERT_SECS", 60)?;
        if upload_convert_secs > 80 {
            return Err(ConfigError::Invalid {
                name: "UPLOAD_CONVERT_SECS",
                reason: "must be between 0 and 80".into(),
            });
        }

        let media_gc_days: i32 = parse_or(src, "MEDIA_GC_DAYS", 7)?;
        if !(0..=3650).contains(&media_gc_days) {
            return Err(ConfigError::Invalid {
                name: "MEDIA_GC_DAYS",
                reason: "must be between 0 (never) and 3650".into(),
            });
        }

        let rate_limit_per_minute: u32 = parse_or(src, "RATE_LIMIT_PER_MINUTE", 600)?;
        let metrics_token = src
            .get("METRICS_TOKEN")
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty());
        if metrics_token.as_ref().is_some_and(|t| t.len() < 16) {
            return Err(ConfigError::Invalid {
                name: "METRICS_TOKEN",
                reason: "must have at least 16 characters".into(),
            });
        }

        Ok(Self {
            rate_limit_per_minute,
            metrics_token: metrics_token.map(Redacted),
            storage,
            media_url_ttl_secs,
            media_max_file_bytes,
            upload_convert_secs,
            max_upload_request_bytes,
            media_gc_days,
            app_env,
            graphql_introspection,
            trust_proxy,
            access_token_ttl_secs,
            refresh_token_ttl_secs,
            password_reset_ttl_secs,
            mailer,
            smtp,
            mail_outbox_dir,
            push,
            two_factor_key: src
                .get("TWO_FACTOR_KEY")
                .map(|k| Redacted(k.trim().to_string())),
            payments,
            donations,
            pretend_work_sources,
            api_public_url,
            reader_public_url,
            bind_addr,
            cors_allowed_origins,
            database_url,
            database_max_connections,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DB: (&str, &str) = ("DATABASE_URL", "postgres://u:p@localhost/db");
    const S3E: (&str, &str) = ("S3_ENDPOINT", "http://127.0.0.1:9000");
    const S3B: (&str, &str) = ("S3_BUCKET", "media");
    const S3A: (&str, &str) = ("S3_ACCESS_KEY", "key");
    const S3S: (&str, &str) = ("S3_SECRET_KEY", "very-secret");

    #[test]
    fn database_url_is_required() {
        let err = Config::from_source(&[("APP_ENV", "development")]).unwrap_err();
        assert!(matches!(err, ConfigError::Missing("DATABASE_URL")));
        assert!(Config::from_source(&[("DATABASE_URL", "mysql://x")]).is_err());
    }

    #[test]
    fn defaults_are_applied() {
        let cfg =
            Config::from_source(&[("APP_ENV", "development"), DB, S3E, S3B, S3A, S3S]).unwrap();
        assert_eq!(cfg.bind_addr.port(), 8787);
        assert!(cfg.cors_allowed_origins.is_empty());
    }

    #[test]
    fn rejects_invalid_port() {
        let err = Config::from_source(&[("API_PORT", "abc"), DB, S3E, S3B, S3A, S3S]).unwrap_err();
        assert!(err.to_string().contains("API_PORT"));
    }

    #[test]
    fn introspection_disabled_in_production() {
        let cfg = Config::from_source(&[
            ("APP_ENV", "production"),
            ("GRAPHQL_INTROSPECTION", "true"),
            ("MAILER", "disabled"),
            DB,
            S3E,
            S3B,
            S3A,
            S3S,
        ])
        .unwrap();
        assert!(!cfg.graphql_introspection);
    }

    #[test]
    fn rejects_wildcard_cors() {
        assert!(
            Config::from_source(&[("CORS_ALLOWED_ORIGINS", "*"), DB, S3E, S3B, S3A, S3S]).is_err()
        );
    }

    #[test]
    fn parses_origins() {
        let cfg = Config::from_source(&[
            (
                "CORS_ALLOWED_ORIGINS",
                "http://localhost:3000/, https://admin.example.com",
            ),
            DB,
            S3E,
            S3B,
            S3A,
            S3S,
        ])
        .unwrap();
        assert_eq!(
            cfg.cors_allowed_origins,
            vec!["http://localhost:3000", "https://admin.example.com"]
        );
    }

    #[test]
    fn file_mailer_rejected_in_production() {
        let err =
            Config::from_source(&[("APP_ENV", "production"), DB, S3E, S3B, S3A, S3S]).unwrap_err();
        assert!(err.to_string().contains("MAILER"));
    }

    #[test]
    fn smtp_mailer_settings() {
        let base = [DB, S3E, S3B, S3A, S3S, ("MAILER", "smtp")];
        let with = |extra: &[(&'static str, &'static str)]| {
            let mut v: Vec<(&str, &str)> = base.to_vec();
            v.extend_from_slice(extra);
            Config::from_source(&v)
        };
        assert!(with(&[("MAIL_FROM", "x@example.com")])
            .unwrap_err()
            .to_string()
            .contains("SMTP_HOST"));
        assert!(with(&[
            ("SMTP_HOST", "smtp.example.com"),
            ("MAIL_FROM", "not an address")
        ])
        .unwrap_err()
        .to_string()
        .contains("MAIL_FROM"));
        assert!(with(&[
            ("SMTP_HOST", "smtp.example.com"),
            ("MAIL_FROM", "x@example.com"),
            ("SMTP_USERNAME", "user"),
        ])
        .unwrap_err()
        .to_string()
        .contains("SMTP_PASSWORD"));

        let config = with(&[
            ("SMTP_HOST", "smtp.example.com"),
            ("SMTP_SECURITY", "tls"),
            ("MAIL_FROM", "Mangytoons <no-reply@example.com>"),
            ("SMTP_USERNAME", "user"),
            ("SMTP_PASSWORD", "smtp-secret-value"),
        ])
        .unwrap();
        let smtp = config.smtp.as_ref().unwrap();
        assert_eq!(smtp.port, 465);
        let debug = format!("{config:?}");
        assert!(!debug.contains("smtp-secret-value"));
    }

    #[test]
    fn refresh_ttl_must_exceed_access_ttl() {
        let err = Config::from_source(&[
            ("ACCESS_TOKEN_TTL_SECONDS", "900"),
            ("REFRESH_TOKEN_TTL_SECONDS", "600"),
            DB,
            S3E,
            S3B,
            S3A,
            S3S,
        ])
        .unwrap_err();
        assert!(err.to_string().contains("REFRESH_TOKEN_TTL_SECONDS"));
    }

    #[test]
    fn storage_config_is_required_and_redacted() {
        let err = Config::from_source(&[DB]).unwrap_err();
        assert!(matches!(err, ConfigError::Missing("S3_ENDPOINT")));
        let cfg = Config::from_source(&[DB, S3E, S3B, S3A, S3S]).unwrap();
        assert!(cfg.storage.auto_create_bucket);
        assert!(!format!("{:?}", cfg).contains("very-secret"));
        assert!(
            Config::from_source(&[DB, S3E, S3B, S3A, S3S, ("MEDIA_URL_TTL_SECONDS", "5")]).is_err()
        );
    }

    #[test]
    fn media_gc_days() {
        let with = |days| Config::from_source(&[DB, S3E, S3B, S3A, S3S, ("MEDIA_GC_DAYS", days)]);
        let default = Config::from_source(&[DB, S3E, S3B, S3A, S3S]).unwrap();
        assert_eq!(default.media_gc_days, 7);
        assert_eq!(with("0").unwrap().media_gc_days, 0);
        assert!(with("-1").is_err());
    }

    #[test]
    fn metrics_token_and_rate_limit() {
        let cfg = Config::from_source(&[DB, S3E, S3B, S3A, S3S]).unwrap();
        assert_eq!(cfg.rate_limit_per_minute, 600);
        assert!(cfg.metrics_token.is_none());

        let token = ("METRICS_TOKEN", "a-long-metrics-token-123");
        let cfg = Config::from_source(&[DB, S3E, S3B, S3A, S3S, token]).unwrap();
        let debug = format!("{cfg:?}");
        assert!(!debug.contains("a-long-metrics-token-123"), "{debug}");
        assert!(debug.contains("<redacted>"));

        let short = ("METRICS_TOKEN", "short");
        assert!(Config::from_source(&[DB, S3E, S3B, S3A, S3S, short]).is_err());
        let off = ("RATE_LIMIT_PER_MINUTE", "0");
        let cfg = Config::from_source(&[DB, S3E, S3B, S3A, S3S, off]).unwrap();
        assert_eq!(cfg.rate_limit_per_minute, 0);
    }
}
