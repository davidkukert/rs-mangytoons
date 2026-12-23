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

    /// For the Android app, before anyone signs in.
    pub async fn app_min_version(&self) -> AppResult<Option<String>> {
        Ok(repos::site::app_min_version(&self.db).await?)
    }

    /// `None`: every app works. Never newer than this API: all the parts have
    /// the same version, so that one would not exist yet and nobody could read.
    pub async fn set_app_min_version(
        &self,
        actor: &Actor,
        version: Option<&str>,
    ) -> AppResult<SiteSettings> {
        actor.require(Permission::SecurityManage)?;
        let version = version.map(str::trim).filter(|v| !v.is_empty());
        if let Some(v) = version {
            let asked = Some(v)
                .filter(|v| !v.contains('-'))
                .and_then(parse_version)
                .ok_or_else(|| AppError::validation("version", "use three numbers, like 0.8.0"))?;
            if Some(asked) > parse_version(env!("CARGO_PKG_VERSION")) {
                return Err(AppError::validation("version", "newer than this site"));
            }
        }
        let mut tx = self.db.begin().await?;
        if repos::site::set_app_min_version(&mut *tx, version).await? {
            audit::record(
                &mut *tx,
                actor,
                "site.app_min_version",
                "site",
                None,
                json!({ "version": version }),
            )
            .await?;
        }
        tx.commit().await?;
        self.site_settings(actor).await
    }
}

/// `1.2.3`, also with what follows in a candidate (`1.2.3-rc.1`).
fn parse_version(v: &str) -> Option<[u16; 3]> {
    let core = v.split_once("-rc.").map_or(v, |(core, _)| core);
    let mut parts = core.split('.').map(|p| {
        (p.len() <= 3 && p.bytes().all(|b| b.is_ascii_digit())).then(|| p.parse().ok())?
    });
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

#[cfg(test)]
mod tests {
    use super::parse_version;

    #[test]
    fn versions_compare_as_numbers() {
        assert_eq!(parse_version("0.10.2"), Some([0, 10, 2]));
        assert_eq!(parse_version("0.8.0-rc.1"), Some([0, 8, 0]));
        assert!(parse_version("0.10.0") > parse_version("0.9.9"));
        for bad in [
            "", "1", "1.2", "1.2.3.4", "1.2.x", "+1.2.3", "1.2.1000", "v1.2.3",
        ] {
            assert_eq!(parse_version(bad), None, "{bad}");
        }
    }
}
