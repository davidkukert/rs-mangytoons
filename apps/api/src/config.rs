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
}

impl FromStr for MailerKind {
    type Err = String;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "file" => Ok(Self::File),
            "disabled" | "none" => Ok(Self::Disabled),
            other => Err(format!("unknown mailer '{other}' (use file|disabled)")),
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
    pub mail_outbox_dir: String,
    pub reader_public_url: String,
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

impl<const N: usize> Source for [(&str, &str); N] {
    fn get(&self, key: &str) -> Option<String> {
        self.iter()
            .find(|(k, _)| *k == key)
            .map(|(_, v)| v.to_string())
            .filter(|v| !v.trim().is_empty())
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
        let reader_public_url = parse_or(
            src,
            "READER_PUBLIC_URL",
            "http://localhost:3000".to_string(),
        )?;

        Ok(Self {
            app_env,
            graphql_introspection,
            trust_proxy,
            access_token_ttl_secs,
            refresh_token_ttl_secs,
            password_reset_ttl_secs,
            mailer,
            mail_outbox_dir,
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

    #[test]
    fn database_url_is_required() {
        let err = Config::from_source(&[("APP_ENV", "development")]).unwrap_err();
        assert!(matches!(err, ConfigError::Missing("DATABASE_URL")));
        assert!(Config::from_source(&[("DATABASE_URL", "mysql://x")]).is_err());
    }

    #[test]
    fn defaults_are_applied() {
        let cfg = Config::from_source(&[("APP_ENV", "development"), DB]).unwrap();
        assert_eq!(cfg.bind_addr.port(), 8787);
        assert!(cfg.cors_allowed_origins.is_empty());
    }

    #[test]
    fn rejects_invalid_port() {
        let err = Config::from_source(&[("API_PORT", "abc"), DB]).unwrap_err();
        assert!(err.to_string().contains("API_PORT"));
    }

    #[test]
    fn introspection_disabled_in_production() {
        let cfg = Config::from_source(&[
            ("APP_ENV", "production"),
            ("GRAPHQL_INTROSPECTION", "true"),
            ("MAILER", "disabled"),
            DB,
        ])
        .unwrap();
        assert!(!cfg.graphql_introspection);
    }

    #[test]
    fn rejects_wildcard_cors() {
        assert!(Config::from_source(&[("CORS_ALLOWED_ORIGINS", "*"), DB]).is_err());
    }

    #[test]
    fn parses_origins() {
        let cfg = Config::from_source(&[
            (
                "CORS_ALLOWED_ORIGINS",
                "http://localhost:3000/, https://admin.example.com",
            ),
            DB,
        ])
        .unwrap();
        assert_eq!(
            cfg.cors_allowed_origins,
            vec!["http://localhost:3000", "https://admin.example.com"]
        );
    }

    #[test]
    fn file_mailer_rejected_in_production() {
        let err = Config::from_source(&[("APP_ENV", "production"), DB]).unwrap_err();
        assert!(err.to_string().contains("MAILER"));
    }

    #[test]
    fn refresh_ttl_must_exceed_access_ttl() {
        let err = Config::from_source(&[
            ("ACCESS_TOKEN_TTL_SECONDS", "900"),
            ("REFRESH_TOKEN_TTL_SECONDS", "600"),
            DB,
        ])
        .unwrap_err();
        assert!(err.to_string().contains("REFRESH_TOKEN_TTL_SECONDS"));
    }
}
