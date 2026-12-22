//! Root query/mutation types, merged from per-domain modules.

mod account;
mod admin;
mod auth;
mod catalog;
mod catalog_admin;
mod content;
mod dashboard;
mod library;
mod notifications;
mod ratings;
mod reports;
mod showcase;
mod system;

use async_graphql::MergedObject;

#[derive(MergedObject, Default)]
#[graphql(name = "Query")]
pub struct QueryRoot(
    system::SystemQuery,
    account::AccountQuery,
    auth::AuthQuery,
    catalog::CatalogQuery,
    content::ContentQuery,
    library::LibraryQuery,
    notifications::NotificationQuery,
    ratings::RatingQuery,
    reports::ReportQuery,
    showcase::ShowcaseQuery,
    admin::AdminQuery,
    dashboard::DashboardQuery,
);

#[derive(MergedObject, Default)]
#[graphql(name = "Mutation")]
pub struct MutationRoot(
    auth::AuthMutation,
    admin::AdminMutation,
    catalog_admin::CatalogAdminMutation,
    content::ContentMutation,
    library::LibraryMutation,
    notifications::NotificationMutation,
    ratings::RatingMutation,
    reports::ReportMutation,
    showcase::ShowcaseMutation,
);
