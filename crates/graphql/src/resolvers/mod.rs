//! Root query/mutation types, merged from per-domain modules.

mod account;
mod admin;
mod auth;
mod catalog;
mod catalog_admin;
mod system;

use async_graphql::MergedObject;

#[derive(MergedObject, Default)]
#[graphql(name = "Query")]
pub struct QueryRoot(
    system::SystemQuery,
    account::AccountQuery,
    auth::AuthQuery,
    catalog::CatalogQuery,
    admin::AdminQuery,
);

#[derive(MergedObject, Default)]
#[graphql(name = "Mutation")]
pub struct MutationRoot(
    auth::AuthMutation,
    admin::AdminMutation,
    catalog_admin::CatalogAdminMutation,
);
