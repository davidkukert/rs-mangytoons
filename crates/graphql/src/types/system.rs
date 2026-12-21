use async_graphql::SimpleObject;

#[derive(SimpleObject)]
pub struct Health {
    /// `ok` when every dependency is reachable, `degraded` otherwise.
    pub status: String,
    pub version: String,
    pub database: bool,
}
