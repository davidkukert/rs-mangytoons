use async_graphql::{Context, Object};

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
}
