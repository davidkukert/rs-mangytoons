//! Sign-in in two steps, with an authenticator app, and the warnings about
//! what happens to the account.

use chrono::{FixedOffset, Utc};
use domain::{
    identity::{SecurityEventKind, User},
    Permission,
};
use infrastructure::{
    crypto,
    mailer::Email,
    repos::{self, two_factor::TwoFactor},
    two_factor::{self, TwoFactorKey},
};
use serde_json::json;
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::{audit, rate_limit::policy, Actor, App, AppError, AppResult};

const RECOVERY_CODES: usize = 10;

pub struct TwoFactorStatus {
    /// The server has the key that this needs.
    pub available: bool,
    pub enabled: bool,
    pub codes_left: i64,
    /// The panel asks for it, and this account opens the panel.
    pub required: bool,
}

/// What the authenticator app needs. Shown once, never logged.
pub struct TwoFactorSetup {
    pub secret: String,
    pub uri: String,
}

fn wrong_code() -> AppError {
    AppError::validation("code", "invalid code")
}

/// Only for the part of an `otpauth:` address that comes from the account.
fn encoded(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'_' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// "Chrome no Windows", as people know it.
fn device_name(user_agent: Option<&str>) -> String {
    let ua = user_agent.unwrap_or_default();
    let find = |names: &[(&str, &'static str)]| {
        names.iter().find(|(k, _)| ua.contains(k)).map(|(_, n)| *n)
    };
    // the order matters: most of them also say they are Chrome or Safari
    let browser = find(&[
        ("Edg", "Edge"),
        ("OPR/", "Opera"),
        ("Firefox/", "Firefox"),
        ("Chrome/", "Chrome"),
        ("Safari/", "Safari"),
    ])
    .unwrap_or("Navegador não reconhecido");
    match find(&[
        ("Android", "Android"),
        ("iPhone", "iPhone"),
        ("iPad", "iPad"),
        ("Windows", "Windows"),
        ("Mac OS", "macOS"),
        ("Linux", "Linux"),
    ]) {
        Some(system) => format!("{browser} no {system}"),
        None => browser.to_string(),
    }
}

impl App {
    fn two_factor_key(&self) -> AppResult<&TwoFactorKey> {
        self.settings
            .two_factor_key
            .as_deref()
            .ok_or_else(|| AppError::Conflict("two-step sign-in is not configured".into()))
    }

    pub async fn my_two_factor(&self, actor: &Actor) -> AppResult<TwoFactorStatus> {
        let user = actor.require_user()?;
        let found = repos::two_factor::find(&self.db, user).await?;
        let on = found.filter(|t| t.enabled_at.is_some());
        Ok(TwoFactorStatus {
            available: self.settings.two_factor_key.is_some(),
            enabled: on.is_some(),
            codes_left: on.map_or(0, |t| t.codes_left),
            required: self.panel_requires_two_factor(user).await?,
        })
    }

    /// Whether an account has it on: its owner, or `users.read`.
    pub async fn two_factor_enabled(&self, actor: &Actor, user: Uuid) -> AppResult<bool> {
        if actor.user_id != Some(user) {
            actor.require(Permission::UsersRead)?;
        }
        Ok(self.enabled_two_factor(user).await?.is_some())
    }

    async fn enabled_two_factor(&self, user: Uuid) -> AppResult<Option<TwoFactor>> {
        let found = repos::two_factor::find(&self.db, user).await?;
        Ok(found.filter(|t| t.enabled_at.is_some()))
    }

    async fn panel_requires_two_factor(&self, user: Uuid) -> AppResult<bool> {
        Ok(repos::groups::leads_any(&self.db, user).await?
            || (repos::site::settings(&self.db).await?.two_factor_for_staff
                && !repos::users::permissions(&self.db, user).await?.is_empty()))
    }

    async fn check_password(&self, actor: &Actor, password: &str) -> AppResult<User> {
        let id = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("pwchange:{id}"), policy::PASSWORD_CHANGE_PER_USER)?;
        let user = repos::users::find_by_id(&self.db, id)
            .await?
            .ok_or(AppError::Unauthenticated)?;
        if crypto::verify_password(password, &user.password_hash) {
            Ok(user)
        } else {
            Err(AppError::validation("password", "incorrect password"))
        }
    }

    /// The second step, when the account has it. Each code works only once.
    pub(crate) async fn check_second_step(
        &self,
        actor: &Actor,
        user: Uuid,
        code: Option<&str>,
    ) -> AppResult<()> {
        let Some(on) = self.enabled_two_factor(user).await? else {
            return Ok(());
        };
        let typed = two_factor::normalize_code(code.unwrap_or_default());
        if typed.is_empty() {
            return Err(AppError::TwoFactorRequired);
        }
        let attempts = format!("2fa:{user}");
        self.rate_limiter
            .hit(&attempts, policy::SECOND_STEPS_PER_USER)?;
        let is_app_code = typed.len() == 6 && typed.bytes().all(|b| b.is_ascii_digit());
        let ok = if is_app_code {
            let secret = self
                .two_factor_key()?
                .open(user, &on.secret)
                .map_err(AppError::internal)?;
            match two_factor::matching_step(&secret, &typed, Utc::now().timestamp()) {
                Some(step) => repos::two_factor::use_step(&self.db, user, step).await?,
                None => false,
            }
        } else {
            let hash = crypto::token_hash(&typed);
            repos::two_factor::use_recovery_code(&self.db, user, &hash).await?
        };
        if !ok {
            self.security_event(
                SecurityEventKind::LoginFailed,
                Some(user),
                actor,
                json!({ "reason": "bad_code" }),
            )
            .await;
            return Err(wrong_code());
        }
        self.rate_limiter.reset(&attempts);
        if !is_app_code {
            self.security_event(
                SecurityEventKind::RecoveryCodeUsed,
                Some(user),
                actor,
                json!({ "left": on.codes_left - 1 }),
            )
            .await;
        }
        Ok(())
    }

    /// A new secret for the app. Nothing changes until `confirm_two_factor`.
    pub async fn start_two_factor(
        &self,
        actor: &Actor,
        password: &str,
    ) -> AppResult<TwoFactorSetup> {
        let key = self.two_factor_key()?;
        let user = self.check_password(actor, password).await?;
        let secret = two_factor::generate_secret();
        let sealed = key.seal(user.id, &secret).map_err(AppError::internal)?;
        if !repos::two_factor::start(&self.db, user.id, &sealed).await? {
            return Err(AppError::Conflict("two-step sign-in is already on".into()));
        }
        let secret = two_factor::base32(&secret);
        Ok(TwoFactorSetup {
            uri: format!(
                "otpauth://totp/Mangytoons:{}?secret={secret}&issuer=Mangytoons",
                encoded(&user.username)
            ),
            secret,
        })
    }

    /// Turns it on with a first code from the app, and ends the other
    /// sessions. Returns the recovery codes, which can't be seen again.
    pub async fn confirm_two_factor(&self, actor: &Actor, code: &str) -> AppResult<Vec<String>> {
        let id = actor.require_user()?;
        let key = self.two_factor_key()?;
        self.rate_limiter
            .hit(&format!("2fa:{id}"), policy::SECOND_STEPS_PER_USER)?;
        let Some(waiting) = repos::two_factor::find(&self.db, id).await? else {
            return Err(AppError::NotFound("two-step setup"));
        };
        let secret = key.open(id, &waiting.secret).map_err(AppError::internal)?;
        let typed = two_factor::normalize_code(code);
        let step = two_factor::matching_step(&secret, &typed, Utc::now().timestamp())
            .ok_or_else(wrong_code)?;
        let mut tx = self.db.begin().await?;
        if !repos::two_factor::enable(&mut *tx, id, step).await? {
            return Err(AppError::Conflict("two-step sign-in is already on".into()));
        }
        let codes = Self::new_recovery_codes(&mut tx, id).await?;
        repos::sessions::revoke_all(&mut *tx, id, actor.session_id).await?;
        tx.commit().await?;
        self.security_event(
            SecurityEventKind::TwoFactorEnabled,
            Some(id),
            actor,
            json!({}),
        )
        .await;
        self.warn(
            id,
            "Verificação em duas etapas ligada",
            "A verificação em duas etapas foi ligada na sua conta. Para entrar, além da senha, \
             vai ser pedido um código do seu aplicativo autenticador."
                .into(),
        )
        .await;
        Ok(codes)
    }

    async fn new_recovery_codes(
        tx: &mut infrastructure::db::PgConnection,
        user: Uuid,
    ) -> AppResult<Vec<String>> {
        let codes: Vec<String> = (0..RECOVERY_CODES)
            .map(|_| two_factor::generate_recovery_code())
            .collect();
        let hashes: Vec<Vec<u8>> = codes
            .iter()
            .map(|c| crypto::token_hash(&two_factor::normalize_code(c)))
            .collect();
        repos::two_factor::replace_recovery_codes(tx, user, &hashes).await?;
        Ok(codes)
    }

    /// New recovery codes in place of all the old ones.
    pub async fn renew_recovery_codes(
        &self,
        actor: &Actor,
        password: &str,
        code: &str,
    ) -> AppResult<Vec<String>> {
        let id = self.check_both_steps(actor, password, code).await?;
        let mut tx = self.db.begin().await?;
        let codes = Self::new_recovery_codes(&mut tx, id).await?;
        tx.commit().await?;
        self.security_event(
            SecurityEventKind::RecoveryCodesRenewed,
            Some(id),
            actor,
            json!({}),
        )
        .await;
        Ok(codes)
    }

    pub async fn disable_two_factor(
        &self,
        actor: &Actor,
        password: &str,
        code: &str,
    ) -> AppResult<()> {
        let id = actor.require_user()?;
        if self.panel_requires_two_factor(id).await? {
            return Err(AppError::Conflict(
                "the panel asks for two-step sign-in".into(),
            ));
        }
        self.check_both_steps(actor, password, code).await?;
        let mut tx = self.db.begin().await?;
        repos::two_factor::remove(&mut tx, id).await?;
        tx.commit().await?;
        self.security_event(
            SecurityEventKind::TwoFactorDisabled,
            Some(id),
            actor,
            json!({}),
        )
        .await;
        self.warn(
            id,
            "Verificação em duas etapas desligada",
            "A verificação em duas etapas foi desligada na sua conta. Para entrar, agora basta a senha."
                .into(),
        )
        .await;
        Ok(())
    }

    async fn check_both_steps(&self, actor: &Actor, password: &str, code: &str) -> AppResult<Uuid> {
        let user = self.check_password(actor, password).await?;
        if self.enabled_two_factor(user.id).await?.is_none() {
            return Err(AppError::Conflict("two-step sign-in is off".into()));
        }
        match self.check_second_step(actor, user.id, Some(code)).await {
            Err(AppError::TwoFactorRequired) => Err(wrong_code()),
            other => other.map(|()| user.id),
        }
    }

    /// For who lost both the phone and the recovery codes. The sessions end
    /// and the person is told by e-mail.
    pub async fn reset_user_two_factor(&self, actor: &Actor, user: Uuid) -> AppResult<()> {
        self.ensure_can_manage(actor, user).await?;
        self.reset_two_factor(actor, user).await.map(|_| ())
    }

    /// The same, from the command line of the server: for the only
    /// administrator there is.
    pub async fn reset_two_factor_by_email(&self, email: &str) -> AppResult<()> {
        let email = domain::validation::normalize_email(email);
        let user = repos::users::find_by_email(&self.db, &email)
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let sending = self.reset_two_factor(&Actor::anonymous(), user.id).await?;
        // the command ends right after this
        if let Some(sending) = sending {
            let _ = sending.await;
        }
        Ok(())
    }

    async fn reset_two_factor(
        &self,
        actor: &Actor,
        user: Uuid,
    ) -> AppResult<Option<JoinHandle<()>>> {
        let mut tx = self.db.begin().await?;
        if !repos::two_factor::remove(&mut tx, user).await? {
            return Err(AppError::Conflict("two-step sign-in is off".into()));
        }
        repos::sessions::revoke_all(&mut *tx, user, None).await?;
        audit::record(
            &mut *tx,
            actor,
            "user.two_factor_reset",
            "user",
            Some(user),
            json!({}),
        )
        .await?;
        tx.commit().await?;
        self.security_event(
            SecurityEventKind::TwoFactorDisabled,
            Some(user),
            actor,
            json!({ "by": "team" }),
        )
        .await;
        Ok(self
            .warn(
                user,
                "Verificação em duas etapas desligada",
                "A equipe do site desligou a verificação em duas etapas da sua conta, e todas as \
                 sessões foram encerradas. Entre com a sua senha e ligue-a de novo no seu perfil."
                    .into(),
            )
            .await)
    }

    /// Warns about a sign-in from a device the account had never used.
    /// `device` is a random name that the app keeps; without it, the browser
    /// is what tells them apart.
    pub(crate) async fn notice_device(
        &self,
        actor: &Actor,
        user: Uuid,
        device: Option<&str>,
        warn: bool,
    ) {
        let agent = actor.user_agent.as_deref();
        let name = match device.map(str::trim).filter(|d| !d.is_empty()) {
            Some(d) => format!("id:{d}"),
            None => format!("ua:{}", agent.unwrap_or_default()),
        };
        let hash = crypto::token_hash(&name);
        let new = match repos::two_factor::remember_device(&self.db, user, &hash, agent).await {
            Ok(new) => new,
            Err(e) => {
                tracing::error!(error = %e, "failed to check the device of a sign-in");
                return;
            }
        };
        if !(new && warn) {
            return;
        }
        self.security_event(SecurityEventKind::NewDevice, Some(user), actor, json!({}))
            .await;
        // Brasília has had no summer time since 2019
        let at = FixedOffset::west_opt(3 * 3600)
            .map(|z| {
                Utc::now()
                    .with_timezone(&z)
                    .format("%d/%m/%Y às %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        self.warn(
            user,
            "Entrada em um aparelho novo",
            format!(
                "Sua conta entrou em um aparelho que ela não usava.\n\nQuando: {at} (horário de Brasília)\n\
                 Aparelho: {}\nEndereço IP: {}\n\nSe foi você, não precisa fazer nada.",
                device_name(agent),
                actor.ip.as_deref().unwrap_or("não informado"),
            ),
        )
        .await;
    }

    /// An e-mail about the safety of the account, sent on the side: who is
    /// signing in doesn't wait for it.
    async fn warn(
        &self,
        user: Uuid,
        subject: &'static str,
        text: String,
    ) -> Option<JoinHandle<()>> {
        if !self.mailer.available() {
            return None;
        }
        let user = match repos::users::find_by_id(&self.db, user).await {
            Ok(Some(u)) => u,
            Ok(None) => return None,
            Err(e) => {
                tracing::error!(error = %e, "failed to warn an account");
                return None;
            }
        };
        let body = format!(
            "Olá, {}!\n\n{text}\n\nSe não foi você, troque a senha agora: isso encerra as outras sessões.\n{}/perfil",
            user.display_name,
            self.settings.reader_public_url.trim_end_matches('/'),
        );
        let mailer = self.mailer.clone();
        Some(tokio::spawn(async move {
            if let Err(e) = mailer.send(Email::new(user.email, subject, body)).await {
                tracing::error!(error = %e, "failed to warn an account");
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_have_names_people_know() {
        let edge =
            "Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/140.0 Safari/537.36 Edg/140.0";
        assert_eq!(device_name(Some(edge)), "Edge no Windows");
        let phone =
            "Mozilla/5.0 (Linux; Android 15) AppleWebKit/537.36 Chrome/140.0 Mobile Safari/537.36";
        assert_eq!(device_name(Some(phone)), "Chrome no Android");
        assert_eq!(device_name(None), "Navegador não reconhecido");
        assert_eq!(encoded("ana b&c"), "ana%20b%26c");
    }
}
