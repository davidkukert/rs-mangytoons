use async_graphql::{OutputType, SimpleObject};

#[derive(SimpleObject, Clone)]
pub struct PageInfo {
    pub has_next_page: bool,
    /// Pass as `after` to fetch the next page.
    pub end_cursor: Option<String>,
}

/// Cursor-paginated list. All list fields share this shape.
#[derive(SimpleObject)]
#[graphql(concrete(name = "WorkConnection", params(super::work::WorkNode)))]
#[graphql(concrete(name = "ChapterConnection", params(super::content::ChapterNode)))]
#[graphql(concrete(
    name = "LibraryEntryConnection",
    params(super::library::LibraryEntryNode)
))]
#[graphql(concrete(name = "FavoriteConnection", params(super::library::FavoriteNode)))]
#[graphql(concrete(
    name = "ReadingHistoryConnection",
    params(super::library::HistoryEntryNode)
))]
#[graphql(concrete(
    name = "NotificationConnection",
    params(super::notification::NotificationNode)
))]
#[graphql(concrete(
    name = "ReportedChapterConnection",
    params(super::report::ReportedChapter)
))]
#[graphql(concrete(
    name = "ModeratedListConnection",
    params(super::reading_list::ModeratedList)
))]
#[graphql(concrete(
    name = "ReadingListConnection",
    params(super::reading_list::ReadingListNode)
))]
#[graphql(concrete(name = "ProfileConnection", params(super::profile::ProfileNode)))]
#[graphql(concrete(
    name = "ModeratedProfileConnection",
    params(super::profile::ModeratedProfile)
))]
#[graphql(concrete(name = "CommentConnection", params(super::comment::CommentNode)))]
#[graphql(concrete(
    name = "ModeratedCommentConnection",
    params(super::comment::ModeratedComment)
))]
#[graphql(concrete(name = "SaleConnection", params(super::billing::SaleNode)))]
#[graphql(concrete(name = "CoinEntryConnection", params(super::billing::CoinEntryNode)))]
#[graphql(concrete(
    name = "DeliveryProblemConnection",
    params(super::delivery::DeliveryProblem)
))]
#[graphql(concrete(name = "CopyrightClaimConnection", params(super::copyright::ClaimNode)))]
#[graphql(concrete(name = "ChapterReviewConnection", params(super::group::ReviewNode)))]
#[graphql(concrete(name = "ScanGroupConnection", params(super::group::GroupNode)))]
#[graphql(concrete(name = "CreatorConnection", params(super::term::CreatorNode)))]
#[graphql(concrete(name = "UserConnection", params(super::user::UserNode)))]
#[graphql(concrete(name = "AuditLogConnection", params(super::audit::AuditLogNode)))]
pub struct Connection<T: OutputType> {
    pub nodes: Vec<T>,
    pub page_info: PageInfo,
    pub total_count: i64,
}

impl<T: OutputType> Connection<T> {
    pub fn from_page<U>(page: application::Page<U>, f: impl FnMut(U) -> T) -> Self {
        let page_info = PageInfo {
            has_next_page: page.has_next_page,
            end_cursor: page.end_cursor.clone(),
        };
        let total_count = page.total_count;
        Self {
            nodes: page.items.into_iter().map(f).collect(),
            page_info,
            total_count,
        }
    }
}
