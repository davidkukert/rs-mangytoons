//! In-memory fixed-window rate limiter (per process; see ADR 0002).

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use crate::AppError;

#[derive(Debug, Clone, Copy)]
pub struct Limit {
    pub max: u32,
    pub window: Duration,
}

impl Limit {
    pub const fn per(max: u32, secs: u64) -> Self {
        Self {
            max,
            window: Duration::from_secs(secs),
        }
    }
}

/// Policies for sensitive operations.
pub mod policy {
    use super::Limit;
    pub const LOGIN_PER_IP: Limit = Limit::per(30, 15 * 60);
    pub const LOGIN_PER_ACCOUNT: Limit = Limit::per(10, 15 * 60);
    /// Codes of the second step: a million of them, three valid at a time.
    pub const SECOND_STEPS_PER_USER: Limit = Limit::per(10, 3600);
    pub const REGISTER_PER_IP: Limit = Limit::per(10, 3600);
    pub const RESET_REQUEST_PER_IP: Limit = Limit::per(10, 3600);
    pub const RESET_REQUEST_PER_ACCOUNT: Limit = Limit::per(3, 3600);
    pub const RESET_CONFIRM_PER_IP: Limit = Limit::per(20, 3600);
    pub const REFRESH_PER_IP: Limit = Limit::per(120, 3600);
    /// New comments and edits.
    pub const COMMENTS_PER_USER: Limit = Limit::per(10, 5 * 60);
    /// Following, blocking and their opposites.
    pub const FOLLOWS_PER_USER: Limit = Limit::per(60, 3600);
    pub const PUSH_PER_USER: Limit = Limit::per(30, 3600);
    /// E-mails asked by the person, to their own address.
    pub const CONFIRMATIONS_PER_USER: Limit = Limit::per(4, 3600);
    /// Pages for offline reading.
    pub const DOWNLOADS_PER_USER: Limit = Limit::per(5000, 3600);
    pub const EXPORTS_PER_USER: Limit = Limit::per(10, 3600);
    /// Chapters opened with coins.
    pub const UNLOCKS_PER_USER: Limit = Limit::per(300, 3600);
    pub const PURCHASES_PER_USER: Limit = Limit::per(20, 3600);
    pub const ORDER_CHECKS_PER_USER: Limit = Limit::per(120, 3600);
    /// Donations started, and asked about while the page to pay is open.
    pub const DONATIONS_PER_IP: Limit = Limit::per(20, 3600);
    pub const DONATION_CHECKS_PER_IP: Limit = Limit::per(900, 3600);
    pub const SOURCES_PER_USER: Limit = Limit::per(200, 3600);
    /// Beyond these, an address stops counting in the results of the ads.
    pub const AD_VIEWS_PER_IP: Limit = Limit::per(600, 3600);
    pub const AD_CLICKS_PER_IP: Limit = Limit::per(30, 3600);
    /// Beyond this, an address stops counting in the reading statistics.
    pub const READINGS_PER_IP: Limit = Limit::per(300, 3600);
    /// Requests of copyright holders, each with an e-mail.
    pub const CLAIMS_PER_IP: Limit = Limit::per(5, 3600);
    pub const CLAIMS_PER_EMAIL: Limit = Limit::per(3, 3600);
    pub const GROUP_INVITES_PER_USER: Limit = Limit::per(30, 3600);
    pub const GROUP_REQUESTS_PER_USER: Limit = Limit::per(3, 86_400);
    pub const REPORTS_PER_USER: Limit = Limit::per(20, 3600);
    pub const PASSWORD_CHANGE_PER_USER: Limit = Limit::per(10, 3600);
}

#[derive(Default)]
pub struct RateLimiter {
    windows: Mutex<HashMap<String, (Instant, u32)>>,
}

impl RateLimiter {
    /// Counts one hit for `key`; fails when the limit is exceeded.
    pub fn hit(&self, key: &str, limit: Limit) -> Result<(), AppError> {
        let now = Instant::now();
        let mut map = self.windows.lock().unwrap_or_else(|p| p.into_inner());
        if map.len() > 50_000 {
            map.retain(|_, (start, _)| now.duration_since(*start) < Duration::from_secs(3600));
        }
        let entry = map.entry(key.to_string()).or_insert((now, 0));
        if now.duration_since(entry.0) >= limit.window {
            *entry = (now, 0);
        }
        entry.1 += 1;
        if entry.1 > limit.max {
            let retry = limit
                .window
                .saturating_sub(now.duration_since(entry.0))
                .as_secs()
                .max(1);
            return Err(AppError::RateLimited {
                retry_after_secs: retry,
            });
        }
        Ok(())
    }

    /// Clears a key (e.g. after a successful login).
    pub fn reset(&self, key: &str) {
        self.windows
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .remove(key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_max_and_resets() {
        let rl = RateLimiter::default();
        let limit = Limit::per(2, 60);
        assert!(rl.hit("k", limit).is_ok());
        assert!(rl.hit("k", limit).is_ok());
        assert!(matches!(
            rl.hit("k", limit),
            Err(AppError::RateLimited { .. })
        ));
        assert!(rl.hit("other", limit).is_ok());
        rl.reset("k");
        assert!(rl.hit("k", limit).is_ok());
    }

    #[test]
    fn window_expires() {
        let rl = RateLimiter::default();
        let limit = Limit {
            max: 1,
            window: Duration::from_millis(10),
        };
        assert!(rl.hit("k", limit).is_ok());
        assert!(rl.hit("k", limit).is_err());
        std::thread::sleep(Duration::from_millis(15));
        assert!(rl.hit("k", limit).is_ok());
    }
}
