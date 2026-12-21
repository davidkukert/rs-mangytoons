use async_graphql::{Context, Object};

use crate::{context::CtxExt, types::system::Health};

#[derive(Default)]
pub struct SystemQuery;

#[Object]
impl SystemQuery {
    /// Service status. Public.
    async fn health(&self, ctx: &Context<'_>) -> Health {
        let h = ctx.app().health().await;
        Health {
            status: if h.database { "ok" } else { "degraded" }.to_string(),
            version: h.version.to_string(),
            database: h.database,
        }
    }
}
