use application::{
    groups::{GroupReport, Member, Membership},
    PageRequest,
};
use async_graphql::{Context, Object, SimpleObject, ID};
use domain::{
    group::{ChapterReview, GroupRequest, ScanGroup, WorkSuggestion},
    Permission,
};

use super::{
    content::{ChapterNode, ImageNode},
    enums::{GroupReason, GroupRole, GroupStatus, ReviewState, SuggestionStatus},
    pagination::Connection,
    work::WorkNode,
};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, ChapterKey, GroupTotalsKey, MediaKey, UserKey, WorkKey},
    scalars::{id_of, DateTime},
};

pub struct GroupNode(pub ScanGroup);

pub struct GroupMembershipNode(pub Membership);

/// The viewer in a group.
#[Object(name = "GroupMembership")]
impl GroupMembershipNode {
    async fn group(&self) -> GroupNode {
        GroupNode(self.0.group.clone())
    }
    async fn role(&self) -> GroupRole {
        self.0.role.into()
    }
    /// `null`: an invitation to answer.
    async fn joined_at(&self) -> Option<DateTime> {
        self.0.joined_at
    }
    /// Appears on the page of the group.
    async fn shown(&self) -> bool {
        self.0.shown
    }
    /// Works in it now: joined, the group is active and, for a leader, the
    /// sign-in has two steps.
    async fn ready(&self) -> bool {
        self.0.joined_at.is_some()
            && self.0.group.status == domain::group::GroupStatus::Active
            && !self.0.needs_two_factor
    }
}

pub struct ReviewNode(pub ChapterReview);

/// A chapter a group sent for the site to publish.
#[Object(name = "ChapterReview")]
impl ReviewNode {
    async fn state(&self) -> ReviewState {
        self.0.state.into()
    }
    /// Why it was returned.
    async fn note(&self) -> &str {
        &self.0.note
    }
    /// When the group wants it out (`null`: when it is approved).
    async fn publish_at(&self) -> Option<DateTime> {
        self.0.publish_at
    }
    async fn submitted_at(&self) -> DateTime {
        self.0.submitted_at
    }
    /// Display name of who sent it and declared there is authorization.
    async fn submitted_by(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        let Some(id) = self.0.submitted_by else {
            return Ok(None);
        };
        let user = ctx
            .loaders()
            .users
            .load_one(UserKey(id))
            .await
            .map_err(load_err)?;
        Ok(user.map(|u| u.display_name))
    }
    async fn decided_at(&self) -> Option<DateTime> {
        self.0.decided_at
    }
    async fn group(&self, ctx: &Context<'_>) -> GqlResult<Option<GroupNode>> {
        let found = ctx.app().get_group(ctx.actor(), self.0.group_id).await;
        Ok(found.gql()?.map(GroupNode))
    }
    async fn chapter(&self, ctx: &Context<'_>) -> GqlResult<Option<ChapterNode>> {
        let found = ctx
            .loaders()
            .catalog
            .load_one(ChapterKey(self.0.chapter_id))
            .await
            .map_err(load_err)?;
        Ok(found.map(ChapterNode))
    }
}

pub struct WorkSuggestionNode(pub WorkSuggestion);

/// A work a group would like to translate.
#[Object(name = "WorkSuggestion")]
impl WorkSuggestionNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn title(&self) -> &str {
        &self.0.title
    }
    /// Where the original is. Always https.
    async fn link(&self) -> Option<&str> {
        Some(self.0.link.as_str()).filter(|l| !l.is_empty())
    }
    async fn note(&self) -> &str {
        &self.0.note
    }
    async fn status(&self) -> SuggestionStatus {
        self.0.status.into()
    }
    async fn answer(&self) -> &str {
        &self.0.answer
    }
    async fn work_id(&self) -> Option<ID> {
        self.0.work_id.map(id_of)
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn group(&self, ctx: &Context<'_>) -> GqlResult<Option<GroupNode>> {
        let found = ctx.app().get_group(ctx.actor(), self.0.group_id).await;
        Ok(found.gql()?.map(GroupNode))
    }
}

/// How much a group may send, and has sent.
#[derive(SimpleObject)]
pub struct GroupLimits {
    /// Its chapters are published without a review.
    pub trusted: bool,
    pub max_megabytes: i64,
    /// Original files; removed ones count until they are really gone.
    pub used_megabytes: i64,
    pub max_chapters_day: i32,
    /// Created in the last 24 hours.
    pub chapters_today: i64,
}

/// What waits for the team of the site.
#[derive(SimpleObject)]
pub struct WaitingFromGroups {
    pub chapters: i64,
    /// Works to add.
    pub suggestions: i64,
    /// Groups people asked for.
    pub requests: i64,
    /// Groups with reports, or with takedowns that repeat.
    pub reports: i64,
}

/// Someone who chose to appear on the page of the group.
#[derive(SimpleObject)]
pub struct GroupCreditedPerson {
    pub display_name: String,
    pub role: GroupRole,
}

#[derive(SimpleObject)]
pub struct GroupReadingDay {
    pub day: chrono::NaiveDate,
    /// Chapters opened.
    pub reads: i64,
    /// Read to the end.
    pub finishes: i64,
}

#[derive(SimpleObject)]
pub struct GroupReadingChapter {
    pub chapter_id: ID,
    pub work_title: String,
    pub display_number: String,
    pub title: String,
    pub reads: i64,
    pub finishes: i64,
}

/// What was read of the chapters credited to the group. Never who read.
#[derive(SimpleObject)]
pub struct GroupStats {
    /// Oldest first, one for each day.
    pub days: Vec<GroupReadingDay>,
    /// The 50 most read.
    pub chapters: Vec<GroupReadingChapter>,
}

impl From<application::groups::GroupStats> for GroupStats {
    fn from(s: application::groups::GroupStats) -> Self {
        Self {
            days: s
                .days
                .into_iter()
                .map(|d| GroupReadingDay {
                    day: d.day,
                    reads: d.reads,
                    finishes: d.finishes,
                })
                .collect(),
            chapters: s
                .chapters
                .into_iter()
                .map(|c| GroupReadingChapter {
                    chapter_id: id_of(c.id),
                    work_title: c.work_title,
                    display_number: c.number.to_string(),
                    title: c.title,
                    reads: c.reads,
                    finishes: c.finishes,
                })
                .collect(),
        }
    }
}

pub struct GroupReportNode(pub GroupReport);

/// Something wrong with a group, without who said it.
#[Object(name = "GroupReport")]
impl GroupReportNode {
    async fn group(&self, ctx: &Context<'_>) -> GqlResult<Option<GroupNode>> {
        let found = ctx.app().get_group(ctx.actor(), self.0.group_id).await;
        Ok(found.gql()?.map(GroupNode))
    }
    async fn reason(&self) -> GroupReason {
        self.0.reason.into()
    }
    async fn details(&self) -> &str {
        &self.0.details
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
}

pub struct GroupRequestNode(pub GroupRequest);

/// Someone asked for a group of theirs in the site.
#[Object(name = "GroupRequest")]
impl GroupRequestNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn name(&self) -> &str {
        &self.0.name
    }
    /// Always https.
    async fn link(&self) -> Option<&str> {
        Some(self.0.link.as_str()).filter(|l| !l.is_empty())
    }
    async fn note(&self) -> &str {
        &self.0.note
    }
    async fn status(&self) -> SuggestionStatus {
        self.0.status.into()
    }
    async fn answer(&self) -> &str {
        &self.0.answer
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn username(&self, ctx: &Context<'_>) -> GqlResult<Option<String>> {
        let user = ctx
            .loaders()
            .users
            .load_one(UserKey(self.0.user_id))
            .await
            .map_err(load_err)?;
        Ok(user.map(|u| u.username))
    }
}

pub struct GroupMemberNode(pub Member);

#[Object(name = "GroupMember")]
impl GroupMemberNode {
    async fn user_id(&self) -> ID {
        id_of(self.0.user_id)
    }
    async fn username(&self) -> &str {
        &self.0.username
    }
    async fn display_name(&self) -> &str {
        &self.0.display_name
    }
    async fn role(&self) -> GroupRole {
        self.0.role.into()
    }
    /// `null`: hasn't answered the invitation.
    async fn joined_at(&self) -> Option<DateTime> {
        self.0.joined_at
    }
    async fn shown(&self) -> bool {
        self.0.shown
    }
    /// Signs in with two steps, as a leader has to.
    async fn two_factor(&self) -> bool {
        self.0.two_factor
    }
}

/// The ones the viewer may see.
pub fn visible(ctx: &Context<'_>, list: Vec<ScanGroup>) -> Vec<GroupNode> {
    list.into_iter()
        .filter(|g| ctx.app().may_see_group(ctx.actor(), g))
        .map(GroupNode)
        .collect()
}

#[derive(SimpleObject)]
#[graphql(name = "GroupLink")]
pub struct GroupLinkNode {
    pub label: String,
    /// Always https.
    pub url: String,
}

impl GroupNode {
    async fn totals(&self, ctx: &Context<'_>) -> GqlResult<(i64, i64)> {
        Ok(ctx
            .loaders()
            .catalog
            .load_one(GroupTotalsKey(self.0.id))
            .await
            .map_err(load_err)?
            .unwrap_or_default())
    }
}

/// People who translate chapters together (scanlators).
#[Object(name = "ScanGroup")]
impl GroupNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn slug(&self) -> &str {
        &self.0.slug
    }
    async fn name(&self) -> &str {
        &self.0.name
    }
    async fn description(&self) -> &str {
        &self.0.description
    }
    /// Sites of the group, written by it.
    async fn links(&self) -> Vec<GroupLinkNode> {
        self.0
            .links
            .iter()
            .map(|l| GroupLinkNode {
                label: l.label.clone(),
                url: l.url.clone(),
            })
            .collect()
    }
    /// Where to give to the group, outside of the site.
    async fn donation_url(&self) -> Option<&str> {
        Some(self.0.donation_url.as_str()).filter(|u| !u.is_empty())
    }
    async fn status(&self) -> GroupStatus {
        self.0.status.into()
    }
    /// Why it has this status. `null` without `groups.manage`.
    async fn status_note(&self, ctx: &Context<'_>) -> Option<&str> {
        ctx.actor()
            .has(Permission::GroupsManage)
            .then_some(self.0.status_note.as_str())
    }
    async fn logo(&self, ctx: &Context<'_>) -> GqlResult<Option<ImageNode>> {
        let Some(id) = self.0.logo_media_id else {
            return Ok(None);
        };
        let media = ctx
            .loaders()
            .catalog
            .load_one(MediaKey(id))
            .await
            .map_err(load_err)?;
        Ok(media.map(|m| ImageNode::signed(ctx.app(), &m)))
    }
    /// Works with published chapters of the group. To list them, use `works`
    /// with `groupId`.
    async fn work_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(self.totals(ctx).await?.0)
    }
    /// Its published chapters.
    async fn chapter_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        Ok(self.totals(ctx).await?.1)
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn follower_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        let (count, _) = ctx
            .app()
            .group_followers(ctx.actor(), self.0.id)
            .await
            .gql()?;
        Ok(count)
    }
    /// The viewer follows it.
    async fn following(&self, ctx: &Context<'_>) -> GqlResult<bool> {
        let (_, mine) = ctx
            .app()
            .group_followers(ctx.actor(), self.0.id)
            .await
            .gql()?;
        Ok(mine)
    }
    /// Who chose to appear, leaders first.
    async fn people(&self, ctx: &Context<'_>) -> GqlResult<Vec<GroupCreditedPerson>> {
        let list = ctx.app().shown_members(self.0.id).await.gql()?;
        Ok(list
            .into_iter()
            .map(|(display_name, role)| GroupCreditedPerson {
                display_name,
                role: role.into(),
            })
            .collect())
    }
    /// The last `days` (1 to 366). `null` for who is not in it nor has
    /// `groups.manage`.
    #[graphql(complexity = "100")]
    async fn stats(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 30)] days: i32,
    ) -> GqlResult<Option<GroupStats>> {
        let stats = ctx
            .app()
            .group_stats(ctx.actor(), self.0.id, days)
            .await
            .gql()?;
        Ok(stats.map(Into::into))
    }
    /// Copyright takedowns of its chapters in the last year. `null` for who is
    /// not in it nor has `groups.manage`.
    async fn takedowns(&self, ctx: &Context<'_>) -> GqlResult<Option<i64>> {
        ctx.app().group_strikes(ctx.actor(), self.0.id).await.gql()
    }
    /// Everyone in the group. `null` for who is not in it nor has `groups.manage`.
    async fn team(&self, ctx: &Context<'_>) -> GqlResult<Option<Vec<GroupMemberNode>>> {
        let list = ctx.app().group_team(ctx.actor(), self.0.id).await.gql()?;
        Ok(list.map(|l| l.into_iter().map(GroupMemberNode).collect()))
    }
    /// `null` for who is not in it nor has `groups.manage`.
    async fn limits(&self, ctx: &Context<'_>) -> GqlResult<Option<GroupLimits>> {
        let usage = ctx.app().group_usage(ctx.actor(), self.0.id).await.gql()?;
        const MB: i64 = 1024 * 1024;
        Ok(usage.map(|(bytes, today)| GroupLimits {
            trusted: self.0.trusted,
            max_megabytes: self.0.max_bytes / MB,
            used_megabytes: (bytes + MB - 1) / MB,
            max_chapters_day: self.0.max_chapters_day,
            chapters_today: today,
        }))
    }
    /// The latest 50. `null` for who is not in it nor has `groups.manage`.
    async fn suggestions(&self, ctx: &Context<'_>) -> GqlResult<Option<Vec<WorkSuggestionNode>>> {
        let list = ctx
            .app()
            .group_suggestions(ctx.actor(), self.0.id)
            .await
            .gql()?;
        Ok(list.map(|l| l.into_iter().map(WorkSuggestionNode).collect()))
    }
    /// Works the group translates, by title. `null` for who is not in it nor
    /// has `groups.manage`.
    #[graphql(complexity = "50 * child_complexity")]
    async fn assigned_works(&self, ctx: &Context<'_>) -> GqlResult<Option<Vec<WorkNode>>> {
        let ids = ctx
            .app()
            .group_work_ids(ctx.actor(), self.0.id)
            .await
            .gql()?;
        let Some(ids) = ids else {
            return Ok(None);
        };
        let mut found = ctx
            .loaders()
            .catalog
            .load_many(ids.iter().map(|id| WorkKey(*id)))
            .await
            .map_err(load_err)?;
        Ok(Some(
            ids.iter()
                .filter_map(|id| found.remove(&WorkKey(*id)))
                .map(WorkNode)
                .collect(),
        ))
    }
    /// Its published chapters, the latest first.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn chapters(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ChapterNode>> {
        let page = ctx
            .app()
            .group_chapters(self.0.id, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, ChapterNode))
    }
}
