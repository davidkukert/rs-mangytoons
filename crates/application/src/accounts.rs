//! The person's right to a copy of their data and to leave (LGPD, art. 18).

use chrono::{Duration, Utc};
use domain::{identity::SecurityEventKind, permission::Permission};
use infrastructure::{crypto, mailer::Email, repos};

use crate::{rate_limit::policy, Actor, App, AppError, AppResult};

/// Marco Civil, art. 15: six months of access records.
const ACCESS_RECORD_DAYS: i64 = 183;

impl App {
    /// A copy of everything kept about the person.
    pub async fn my_data(&self, actor: &Actor) -> AppResult<serde_json::Value> {
        let user = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("export:{user}"), policy::EXPORTS_PER_USER)?;
        Ok(repos::accounts::export(&self.db, user).await?)
    }

    /// Erases the account for good. Who works in the panel leaves the role
    /// first: the panel must not lose its last administrator this way.
    pub async fn delete_account(&self, actor: &Actor, password: &str) -> AppResult<()> {
        let id = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("pwchange:{id}"), policy::PASSWORD_CHANGE_PER_USER)?;
        let user = repos::users::find_by_id(&self.db, id)
            .await?
            .ok_or(AppError::Unauthenticated)?;
        if !crypto::verify_password(password, &user.password_hash) {
            return Err(AppError::validation("password", "incorrect password"));
        }
        let mut tx = self.db.begin().await?;
        // purchases and roles of the person wait for this lock
        repos::billing::lock_user(&mut tx, id).await?;
        if repos::users::permissions(&mut *tx, id)
            .await?
            .contains(&Permission::AdminAccess)
        {
            return Err(AppError::Conflict(
                "people with access to the panel must leave the role first".into(),
            ));
        }
        repos::accounts::delete(&mut tx, id).await?;
        tx.commit().await?;
        self.security_event(
            SecurityEventKind::AccountDeleted,
            None,
            actor,
            serde_json::json!({}),
        )
        .await;
        if self.mailer.available() {
            let body = format!(
                "Olá, {}!\n\nSua conta no Mangytoons foi excluída, como você pediu, com sua biblioteca, listas, \
                 comentários e histórico.\n\nSe você fez compras, o registro delas fica guardado sem o seu nome, \
                 pelo prazo que a lei exige.",
                user.display_name
            );
            if let Err(e) = self
                .mailer
                .send(Email::new(user.email, "Sua conta foi excluída", body))
                .await
            {
                tracing::warn!(error = %e, "account deletion not confirmed by e-mail");
            }
        }
        Ok(())
    }

    /// Run every hour.
    pub async fn forget_old_access(&self) -> AppResult<()> {
        let before = Utc::now() - Duration::days(ACCESS_RECORD_DAYS);
        repos::accounts::forget_access(&self.db, before).await?;
        self.forget_unconfirmed_claims().await
    }
}
