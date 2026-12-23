//! Root query/mutation types, merged from per-domain modules.

mod account;
mod admin;
mod ads;
mod auth;
mod billing;
mod catalog;
mod catalog_admin;
mod comments;
mod content;
mod dashboard;
mod deliveries;
pub(crate) mod discovery;
mod downloads;
mod library;
mod notifications;
mod profiles;
mod ratings;
mod reading_lists;
mod reports;
mod showcase;
mod sources;
mod stats;
mod system;

use async_graphql::MergedObject;

#[derive(MergedObject, Default)]
#[graphql(name = "Query")]
pub struct QueryRoot(
    system::SystemQuery,
    ads::AdQuery,
    account::AccountQuery,
    auth::AuthQuery,
    catalog::CatalogQuery,
    comments::CommentQuery,
    content::ContentQuery,
    library::LibraryQuery,
    notifications::NotificationQuery,
    profiles::ProfileQuery,
    ratings::RatingQuery,
    reading_lists::ReadingListQuery,
    reports::ReportQuery,
    showcase::ShowcaseQuery,
    sources::SourceQuery,
    stats::StatsQuery,
    admin::AdminQuery,
    billing::BillingQuery,
    dashboard::DashboardQuery,
    deliveries::DeliveryQuery,
    discovery::DiscoveryQuery,
    downloads::DownloadsQuery,
);

#[derive(MergedObject, Default)]
#[graphql(name = "Mutation")]
pub struct MutationRoot(
    ads::AdMutation,
    auth::AuthMutation,
    admin::AdminMutation,
    catalog_admin::CatalogAdminMutation,
    comments::CommentMutation,
    content::ContentMutation,
    deliveries::DeliveryMutation,
    discovery::DiscoveryMutation,
    downloads::DownloadsMutation,
    billing::BillingMutation,
    library::LibraryMutation,
    notifications::NotificationMutation,
    profiles::ProfileMutation,
    ratings::RatingMutation,
    reading_lists::ReadingListMutation,
    reports::ReportMutation,
    showcase::ShowcaseMutation,
    sources::SourceMutation,
    stats::StatsMutation,
);
