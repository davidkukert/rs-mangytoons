//! Texts of the public pages (`pages.manage`).

use domain::{
    billing::TERMS_VERSION,
    page::{SitePage, MAX_PAGE_BODY},
    Permission, Timestamp,
};
use infrastructure::repos;
use serde_json::json;

use crate::{audit, Actor, App, AppError, AppResult};

pub struct PageText {
    pub body: String,
    /// Empty while it is the text that comes with the site.
    pub updated_at: Option<Timestamp>,
}

/// The text that comes with the site.
fn original(page: SitePage) -> &'static str {
    match page {
        SitePage::About => include_str!("pages/about.md"),
        SitePage::Terms => include_str!("pages/terms.md"),
        SitePage::Privacy => include_str!("pages/privacy.md"),
        SitePage::Copyright => include_str!("pages/copyright.md"),
    }
}

impl App {
    pub async fn site_page(&self, page: SitePage) -> AppResult<PageText> {
        let written = repos::pages::latest(&self.db, page)
            .await?
            .and_then(|v| Some((v.body?, v.created_at)));
        Ok(match written {
            Some((body, at)) => PageText {
                body,
                updated_at: Some(at),
            },
            None => PageText {
                body: original(page).into(),
                updated_at: None,
            },
        })
    }

    /// Without a text, the original comes back.
    pub async fn save_site_page(
        &self,
        actor: &Actor,
        page: SitePage,
        body: Option<&str>,
    ) -> AppResult<PageText> {
        let me = actor.require(Permission::PagesManage)?;
        let body = body.map(|b| b.replace("\r\n", "\n").trim().to_owned());
        if let Some(b) = &body {
            if b.is_empty() {
                return Err(AppError::validation("body", "required"));
            }
            if b.chars().count() > MAX_PAGE_BODY {
                return Err(AppError::validation("body", "too long"));
            }
        }
        let now = self.site_page(page).await?;
        let same = match &body {
            Some(b) => b == now.body.trim(),
            None => now.updated_at.is_none(),
        };
        if same {
            return Ok(now);
        }
        let mut tx = self.db.begin().await?;
        repos::pages::add(&mut *tx, page, body.as_deref(), me).await?;
        audit::record(
            &mut *tx,
            actor,
            "site.page_changed",
            "site",
            None,
            json!({ "page": page.as_str(), "original": body.is_none() }),
        )
        .await?;
        tx.commit().await?;
        self.site_page(page).await
    }

    /// What a buyer accepts now: the moment the text was saved, or the version
    /// of the original.
    pub(crate) async fn terms_version(&self) -> AppResult<String> {
        Ok(self
            .site_page(SitePage::Terms)
            .await?
            .updated_at
            .map_or_else(|| TERMS_VERSION.into(), |at| at.to_rfc3339()))
    }
}
