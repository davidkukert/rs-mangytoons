//! GraphQL layer: schema, types, thin resolvers, DataLoaders and error mapping.
//!
//! Resolvers only validate/convert input, call a use case on
//! [`application::App`] and convert the result.
// the merged queries and mutations nest one type for each module
#![recursion_limit = "256"]

pub mod context;
pub mod error;
pub mod loaders;
pub mod resolvers;
pub mod scalars;
pub mod types;

use application::{Actor, App};
use async_graphql::{EmptySubscription, Request, Schema};

pub use resolvers::{MutationRoot, QueryRoot};

pub type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

#[derive(Debug, Clone)]
pub struct SchemaOptions {
    pub introspection: bool,
    pub max_depth: usize,
    pub max_complexity: usize,
}

impl Default for SchemaOptions {
    fn default() -> Self {
        Self {
            introspection: true,
            max_depth: 15,
            max_complexity: 2000,
        }
    }
}

pub fn build_schema(app: App, opts: &SchemaOptions) -> AppSchema {
    let mut builder = Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .data(app)
    .limit_depth(opts.max_depth)
    .limit_complexity(opts.max_complexity)
    .limit_recursive_depth(32)
    .limit_directives(10);
    if !opts.introspection {
        builder = builder.disable_introspection();
    }
    builder.finish()
}

/// Attaches per-request data (actor and request-scoped DataLoaders).
pub fn prepare_request(app: &App, request: Request, actor: Actor) -> Request {
    let loaders = loaders::Loaders::new(app.clone(), actor.user_id);
    request.data(actor).data(loaders)
}

/// Schema in SDL, used for documentation and contract tests.
pub fn sdl() -> String {
    Schema::build(
        QueryRoot::default(),
        MutationRoot::default(),
        EmptySubscription,
    )
    .finish()
    .sdl()
}
