use async_graphql::{Context, Json, Object};

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    types::user::UserNode,
};

#[derive(Default)]
pub struct AccountQuery;

#[Object]
impl AccountQuery {
    /// The authenticated user, or `null` for anonymous requests.
    async fn me(&self, ctx: &Context<'_>) -> GqlResult<Option<UserNode>> {
        Ok(ctx.app().me(ctx.actor()).await.gql()?.map(UserNode::from))
    }

    /// A copy of everything kept about the caller, to download.
    async fn my_data(&self, ctx: &Context<'_>) -> GqlResult<Json<serde_json::Value>> {
        Ok(Json(ctx.app().my_data(ctx.actor()).await.gql()?))
    }
}
