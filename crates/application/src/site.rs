//! Choices that hold for the whole site (`security.manage`).

use domain::Permission;
use infrastructure::repos;
pub use infrastructure::repos::site::SiteSettings;
use serde_json::json;

use crate::{audit, Actor, App, AppError, AppResult};

impl App {
    pub async fn site_settings(&self, actor: &Actor) -> AppResult<SiteSettings> {
        actor.require(Permission::SecurityManage)?;
        Ok(repos::site::settings(&self.db).await?)
    }

    /// Works for adults can be published. Turning it on asks someone to
    /// answer for the age check that the law requires.
    pub async fn set_adult_works(
        &self,
        actor: &Actor,
        enabled: bool,
        takes_responsibility: bool,
    ) -> AppResult<SiteSettings> {
        actor.require(Permission::SecurityManage)?;
        if enabled && !takes_responsibility {
            return Err(AppError::validation("takesResponsibility", "required"));
        }
        let mut tx = self.db.begin().await?;
        if repos::site::set_adult_works(&mut tx, enabled).await? {
            audit::record(
                &mut *tx,
                actor,
                "site.adult_works",
                "site",
                None,
                json!({ "enabled": enabled }),
            )
            .await?;
        }
        tx.commit().await?;
        self.site_settings(actor).await
    }

    /// The panel only opens for who has the second step. Who turns it on has
    /// it already: nobody locks themself out.
    pub async fn set_two_factor_for_staff(
        &self,
        actor: &Actor,
        enabled: bool,
    ) -> AppResult<SiteSettings> {
        let me = actor.require(Permission::SecurityManage)?;
        if enabled && !self.two_factor_enabled(actor, me).await? {
            return Err(AppError::Conflict(
                "turn on your own two-step sign-in first".into(),
            ));
        }
        let mut tx = self.db.begin().await?;
        if repos::site::set_two_factor_for_staff(&mut *tx, enabled).await? {
            audit::record(
                &mut *tx,
                actor,
                "site.two_factor_for_staff",
                "site",
                None,
                json!({ "enabled": enabled }),
            )
            .await?;
        }
        tx.commit().await?;
        self.site_settings(actor).await
    }
}
