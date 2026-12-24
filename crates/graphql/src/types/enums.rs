//! GraphQL mirrors of domain enums.

use async_graphql::Enum;

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::catalog::WorkType")]
pub enum WorkType {
    Manga,
    Manhwa,
    Manhua,
    Webtoon,
    Comic,
    Other,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::catalog::WorkStatus")]
pub enum WorkStatus {
    Ongoing,
    Completed,
    Hiatus,
    Cancelled,
    Upcoming,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::catalog::PublicationStatus")]
pub enum PublicationStatus {
    Draft,
    Published,
    Archived,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::group::GroupStatus")]
pub enum GroupStatus {
    Active,
    /// Nobody sees it, and its people can't work.
    Suspended,
    /// Its page stays; nobody works in it anymore.
    Closed,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::catalog::ContentRating")]
pub enum ContentRating {
    Safe,
    Suggestive,
    Mature,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::catalog::ReadingDirection")]
pub enum ReadingDirection {
    Rtl,
    Ltr,
    Vertical,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::catalog::TaxonomyKind")]
pub enum TaxonomyKind {
    Genre,
    Category,
    Tag,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::identity::UserStatus")]
pub enum UserStatus {
    Active,
    Suspended,
    Banned,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq, Default)]
#[graphql(remote = "application::catalog::WorkSort")]
pub enum WorkSort {
    TitleAsc,
    #[default]
    UpdatedDesc,
    CreatedDesc,
    Popular,
    LatestChapter,
    /// Best rated first; works with few ratings come last.
    TopRated,
}

/// Library ordering.
#[derive(Enum, Copy, Clone, Eq, PartialEq, Default)]
#[graphql(remote = "application::library::LibrarySort")]
pub enum LibrarySort {
    /// Most recently changed first (default).
    #[default]
    UpdatedDesc,
    TitleAsc,
    /// Newest published chapter first.
    LatestChapter,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::content::ChapterStatus")]
pub enum ChapterStatus {
    Draft,
    Published,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::library::LibraryStatus")]
pub enum LibraryStatus {
    Reading,
    PlanToRead,
    Completed,
    OnHold,
    Dropped,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::showcase::AnnouncementTone")]
pub enum AnnouncementTone {
    Info,
    Warning,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::report::ReportKind")]
pub enum ReportKind {
    MissingPage,
    WrongOrder,
    Unreadable,
    Other,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::report::ReportStatus")]
pub enum ReportStatus {
    Open,
    Resolved,
    Rejected,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(
    remote = "domain::copyright::ClaimStatus",
    name = "CopyrightClaimStatus"
)]
pub enum ClaimStatus {
    /// The e-mail was not confirmed: never listed.
    Unconfirmed,
    Open,
    Rejected,
    /// The content is down.
    Upheld,
    /// It was down, and a decision brought it back.
    Restored,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::copyright::ClaimRole", name = "CopyrightClaimRole")]
pub enum ClaimRole {
    Holder,
    /// Speaks for the holder.
    Representative,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::notification::NotificationKind")]
pub enum NotificationKind {
    /// A chapter of a work the user follows was published.
    NewChapter,
    /// A problem the user reported in the chapter was resolved.
    ReportResolved,
    /// A list of the user was approved and is public now.
    ListApproved,
    /// A list of the user was not approved and is private again.
    ListRefused,
    /// A list of the user was taken down by a moderator.
    ListHidden,
    ListRestored,
    /// Someone answered a comment of the user.
    CommentReply,
    /// Someone the user follows published a list.
    NewList,
    /// What a moderator decided about the user's page.
    ProfileApproved,
    ProfileRefused,
    ProfileHidden,
    ProfileRestored,
    /// The paid access is about to end.
    AccessEnding,
    /// A group asks the user to join it.
    GroupInvite,
    /// What was decided about a chapter of the user's group.
    GroupApproved,
    GroupReturned,
    /// What was decided about a work the group suggested.
    GroupWorkAccepted,
    GroupWorkRefused,
    /// Something of the group is off the air for copyright.
    GroupTakenDown,
    /// About the group the reader asked for: `subject` is its name.
    GroupCreated,
    GroupRefused,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::group::ReviewState")]
pub enum ReviewState {
    Waiting,
    Approved,
    /// The group fixes it and sends it again.
    Returned,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::group::SuggestionStatus")]
pub enum SuggestionStatus {
    Waiting,
    Accepted,
    Refused,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::group::GroupReason")]
pub enum GroupReason {
    /// A link goes somewhere dangerous or deceiving.
    Link,
    /// Pretends to be another group.
    Impersonation,
    /// Its name, description or image.
    Content,
    Other,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::group::GroupRole")]
pub enum GroupRole {
    /// Also takes care of the people and the page of the group.
    Leader,
    Member,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::notification::NotificationTopic")]
pub enum NotificationTopic {
    /// Chapters of works one reads or favorited.
    NewChapter,
    /// Answers to one's comments.
    CommentReply,
    /// Lists published by people one follows.
    NewList,
    AccessEnding,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::notification::NotificationChannel")]
pub enum NotificationChannel {
    /// The notices inside the site.
    Bell,
    /// Messages to the browsers where push is on, even with the site closed.
    Push,
    /// The daily digest, once the address is confirmed.
    Email,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::notification::DeliveryStatus")]
pub enum DeliveryStatus {
    /// In the queue, perhaps for another attempt.
    Pending,
    Sent,
    /// No more attempts; see `retryDelivery`.
    Failed,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::comment::CommentReason")]
pub enum CommentReason {
    Offensive,
    /// Gives the story away without the spoiler mark.
    Spoiler,
    Spam,
    Other,
}

/// Why the coins of someone changed.
#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::billing::CoinEntryKind")]
pub enum CoinEntryKind {
    Purchase,
    /// The money of a purchase went back.
    Refund,
    /// A chapter was opened.
    Unlock,
    /// The chapter was removed while it was still paid.
    UnlockReturned,
    /// Given by the team.
    Courtesy,
    /// Taken by the team.
    Correction,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::billing::OrderStatus")]
pub enum OrderStatus {
    /// Waiting for the payment.
    Open,
    Paid,
    Expired,
    /// The access is over; the money is on its way back.
    Refunding,
    Refunded,
}

#[derive(Enum, Copy, Clone, Eq, PartialEq)]
#[graphql(remote = "domain::page::SitePage")]
pub enum SitePage {
    About,
    Terms,
    Privacy,
    Copyright,
}
