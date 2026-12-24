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
mod copyright;
mod dashboard;
mod deliveries;
pub(crate) mod discovery;
mod downloads;
mod groups;
mod library;
mod notifications;
mod profiles;
mod ratings;
mod reading_lists;
mod reports;
mod showcase;
mod site;
mod sources;
mod stats;
mod system;
mod two_factor;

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
    groups::GroupQuery,
    library::LibraryQuery,
    notifications::NotificationQuery,
    profiles::ProfileQuery,
    ratings::RatingQuery,
    reading_lists::ReadingListQuery,
    reports::ReportQuery,
    copyright::CopyrightQuery,
    showcase::ShowcaseQuery,
    site::SiteQuery,
    sources::SourceQuery,
    stats::StatsQuery,
    two_factor::TwoFactorQuery,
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
    groups::GroupMutation,
    library::LibraryMutation,
    notifications::NotificationMutation,
    profiles::ProfileMutation,
    ratings::RatingMutation,
    reading_lists::ReadingListMutation,
    reports::ReportMutation,
    copyright::CopyrightMutation,
    showcase::ShowcaseMutation,
    site::SiteMutation,
    sources::SourceMutation,
    stats::StatsMutation,
    two_factor::TwoFactorMutation,
);
