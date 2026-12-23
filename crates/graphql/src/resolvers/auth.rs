use application::auth::{Credentials, RegisterInput};
use async_graphql::{Context, InputObject, Json, Object, ID};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::parse_id,
    types::user::{AuthPayload, SessionNode, UserNode},
};

#[derive(InputObject)]
pub struct RegisterInputGql {
    #[graphql(validator(max_length = 254))]
    pub email: String,
    #[graphql(validator(max_length = 32))]
    pub username: String,
    #[graphql(validator(max_length = 64))]
    pub display_name: Option<String>,
    #[graphql(validator(max_length = 128))]
    pub password: String,
    /// Random name that the app keeps in the device, to warn about new ones.
    #[graphql(validator(max_length = 64))]
    pub device: Option<String>,
}

#[derive(InputObject)]
pub struct LoginInput {
    /// E-mail or username.
    #[graphql(validator(max_length = 254))]
    pub login: String,
    #[graphql(validator(max_length = 128))]
    pub password: String,
    /// Asked by the error `TWO_FACTOR_REQUIRED`: the code of the authenticator
    /// app, or a recovery code.
    #[graphql(validator(max_length = 32))]
    pub code: Option<String>,
    /// Random name that the app keeps in the device, to warn about new ones.
    #[graphql(validator(max_length = 64))]
    pub device: Option<String>,
}

#[derive(InputObject)]
pub struct UpdateProfileInput {
    #[graphql(validator(max_length = 64))]
    pub display_name: Option<String>,
    /// Replaces the preferences object (max 8 KiB).
    pub preferences: Option<Json<serde_json::Value>>,
}

#[derive(Default)]
pub struct AuthQuery;

#[Object]
impl AuthQuery {
    /// Live sessions of the authenticated user.
    async fn my_sessions(&self, ctx: &Context<'_>) -> GqlResult<Vec<SessionNode>> {
        let list = ctx.app().my_sessions(ctx.actor()).await.gql()?;
        let current = ctx.actor().session_id;
        Ok(list
            .into_iter()
            .map(|s| SessionNode::new(s, current))
            .collect())
    }
}

#[derive(Default)]
pub struct AuthMutation;

#[Object]
impl AuthMutation {
    /// Creates a reader account and signs in.
    async fn register(
        &self,
        ctx: &Context<'_>,
        #[graphql(name = "input")] input: RegisterInputGql,
    ) -> GqlResult<AuthPayload> {
        let input = RegisterInput {
            email: input.email,
            username: input.username,
            display_name: input.display_name,
            password: input.password,
            device: input.device,
        };
        Ok(ctx.app().register(ctx.actor(), input).await.gql()?.into())
    }

    async fn login(&self, ctx: &Context<'_>, input: LoginInput) -> GqlResult<AuthPayload> {
        Ok(ctx
            .app()
            .login(
                ctx.actor(),
                Credentials {
                    login: input.login,
                    password: input.password,
                    code: input.code,
                    device: input.device,
                },
            )
            .await
            .gql()?
            .into())
    }

    /// Rotates the token pair. The previous refresh token stops working.
    async fn refresh_token(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 128))] refresh_token: String,
    ) -> GqlResult<AuthPayload> {
        Ok(ctx
            .app()
            .refresh(ctx.actor(), &refresh_token)
            .await
            .gql()?
            .into())
    }

    /// Ends the current session.
    async fn logout(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        ctx.app().logout(ctx.actor()).await.gql()
    }

    /// Ends every session of the current user. Returns how many were revoked.
    async fn logout_all(&self, ctx: &Context<'_>) -> GqlResult<i32> {
        Ok(ctx.app().logout_all(ctx.actor()).await.gql()? as i32)
    }

    async fn revoke_session(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        ctx.app()
            .revoke_my_session(ctx.actor(), parse_id(&id, "id")?)
            .await
            .gql()
    }

    /// Always returns `true`, whether or not the e-mail exists.
    async fn request_password_reset(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 254))] email: String,
    ) -> GqlResult<bool> {
        ctx.app()
            .request_password_reset(ctx.actor(), &email)
            .await
            .gql()?;
        Ok(true)
    }

    /// Sets a new password using a single-use token; ends all sessions.
    async fn reset_password(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 128))] token: String,
        #[graphql(validator(max_length = 128))] new_password: String,
    ) -> GqlResult<bool> {
        ctx.app()
            .reset_password(ctx.actor(), &token, &new_password)
            .await
            .gql()?;
        Ok(true)
    }

    /// Changes the password; other sessions are ended.
    async fn change_password(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 128))] current_password: String,
        #[graphql(validator(max_length = 128))] new_password: String,
    ) -> GqlResult<bool> {
        ctx.app()
            .change_password(ctx.actor(), &current_password, &new_password)
            .await
            .gql()?;
        Ok(true)
    }

    /// Erases the caller's account for good; purchases stay without the person.
    async fn delete_account(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 128))] password: String,
    ) -> GqlResult<bool> {
        ctx.app()
            .delete_account(ctx.actor(), &password)
            .await
            .gql()?;
        Ok(true)
    }

    async fn update_profile(
        &self,
        ctx: &Context<'_>,
        input: UpdateProfileInput,
    ) -> GqlResult<UserNode> {
        let profile = ctx
            .app()
            .update_profile(
                ctx.actor(),
                input.display_name,
                input.preferences.map(|j| j.0),
            )
            .await
            .gql()?;
        Ok(profile.into())
    }
}
