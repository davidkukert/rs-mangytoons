//! Root query/mutation types, merged from per-domain modules.

mod account;
mod catalog;
mod system;

use async_graphql::{EmptyMutation, MergedObject};

#[derive(MergedObject, Default)]
#[graphql(name = "Query")]
pub struct QueryRoot(
    system::SystemQuery,
    account::AccountQuery,
    catalog::CatalogQuery,
);

pub type MutationRoot = EmptyMutation;
