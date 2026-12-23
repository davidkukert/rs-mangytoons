use async_graphql::{Context, Object, SimpleObject, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
};

/// Sign-in in two steps of the caller.
#[derive(SimpleObject)]
pub struct TwoFactor {
    /// The site offers it.
    pub available: bool,
    pub enabled: bool,
    pub recovery_codes_left: i64,
    /// The panel asks for it: this account can't turn it off.
    pub required: bool,
}

/// What the authenticator app needs; can't be seen again.
#[derive(SimpleObject)]
pub struct TwoFactorSetup {
    pub secret: String,
    /// `otpauth:` address, to show as a QR code.
    pub uri: String,
}

#[derive(Default)]
pub struct TwoFactorQuery;

#[Object]
impl TwoFactorQuery {
    async fn my_two_factor(&self, ctx: &Context<'_>) -> GqlResult<TwoFactor> {
        let t = ctx.app().my_two_factor(ctx.actor()).await.gql()?;
        Ok(TwoFactor {
            available: t.available,
            enabled: t.enabled,
            recovery_codes_left: t.codes_left,
            required: t.required,
        })
    }
}

#[derive(Default)]
pub struct TwoFactorMutation;

#[Object]
impl TwoFactorMutation {
    /// Nothing changes until `confirmTwoFactor`.
    async fn start_two_factor(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 128))] password: String,
    ) -> GqlResult<TwoFactorSetup> {
        let s = ctx
            .app()
            .start_two_factor(ctx.actor(), &password)
            .await
            .gql()?;
        Ok(TwoFactorSetup {
            secret: s.secret,
            uri: s.uri,
        })
    }

    /// Turns it on with a first code, ends the other sessions and returns the
    /// recovery codes, which can't be seen again.
    async fn confirm_two_factor(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 32))] code: String,
    ) -> GqlResult<Vec<String>> {
        ctx.app().confirm_two_factor(ctx.actor(), &code).await.gql()
    }

    /// New recovery codes in place of the old ones.
    async fn renew_recovery_codes(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 128))] password: String,
        #[graphql(validator(max_length = 32))] code: String,
    ) -> GqlResult<Vec<String>> {
        ctx.app()
            .renew_recovery_codes(ctx.actor(), &password, &code)
            .await
            .gql()
    }

    async fn disable_two_factor(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 128))] password: String,
        #[graphql(validator(max_length = 32))] code: String,
    ) -> GqlResult<bool> {
        ctx.app()
            .disable_two_factor(ctx.actor(), &password, &code)
            .await
            .gql()?;
        Ok(true)
    }

    /// For who lost the phone and the recovery codes: turns it off and ends
    /// the sessions. Requires `users.manage`, and `roles.manage` for accounts
    /// of the team.
    async fn reset_user_two_factor(&self, ctx: &Context<'_>, user_id: ID) -> GqlResult<bool> {
        ctx.app()
            .reset_user_two_factor(ctx.actor(), parse_id(&user_id, "userId")?)
            .await
            .gql()?;
        Ok(true)
    }
}
