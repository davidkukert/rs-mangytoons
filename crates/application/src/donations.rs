//! The parts of the site about money, and the gifts people send. A donation
//! gives nothing in return: nothing about it is kept, not even that it was made.

pub use infrastructure::donations::Donation;
use infrastructure::repos;

use crate::{auth::ip_key, rate_limit::policy, Actor, App, AppError, AppResult};

/// From R$ 1,00, the least the provider takes, to R$ 1.000,00.
const AMOUNT: std::ops::RangeInclusive<i32> = 100..=100_000;

/// What the panel turned on, and what the server is ready for.
pub struct SiteParts {
    pub sales: bool,
    pub donations: bool,
    pub can_charge: bool,
    pub can_donate: bool,
    pub donations_test: bool,
    pub group_requests: bool,
    pub groups: bool,
}

fn provider_error(e: String) -> AppError {
    tracing::error!(error = %e, "donation provider");
    AppError::Conflict("the donation provider did not answer".into())
}

impl App {
    pub async fn site_parts(&self) -> AppResult<SiteParts> {
        let s = repos::billing::settings(&self.db).await?;
        let can_donate = self.donations.available();
        Ok(SiteParts {
            sales: s.sales_enabled,
            donations: s.donations_enabled && can_donate,
            can_charge: self.payments.available(),
            can_donate,
            donations_test: self.donations.pretends(),
            group_requests: repos::groups::requests_open(&self.db).await?,
            groups: repos::groups::any_shown(&self.db).await?,
        })
    }

    pub async fn start_donation(&self, actor: &Actor, amount_cents: i32) -> AppResult<Donation> {
        if !AMOUNT.contains(&amount_cents) {
            return Err(AppError::validation("amountCents", "must be 100 to 100000"));
        }
        if !self.site_parts().await?.donations {
            return Err(AppError::NotFound("donations"));
        }
        self.rate_limiter.hit(
            &format!("donate:{}", ip_key(actor)),
            policy::DONATIONS_PER_IP,
        )?;
        self.donations
            .start(amount_cents)
            .await
            .map_err(provider_error)
    }

    /// Also with the donations turned off meanwhile: the money may be on its way.
    pub async fn donation_paid(&self, actor: &Actor, reference: &str) -> AppResult<bool> {
        self.rate_limiter.hit(
            &format!("donation:{}", ip_key(actor)),
            policy::DONATION_CHECKS_PER_IP,
        )?;
        self.donations
            .is_paid(reference)
            .await
            .map_err(provider_error)
    }
}
