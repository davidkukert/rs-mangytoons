use application::PageRequest;
use async_graphql::{Context, InputObject, Object, Upload, ID};
use domain::group::{GroupDraft, GroupLink};

use super::content::read_uploads;
use crate::{
    context::CtxExt,
    error::{invalid, GqlResult, ResultExt},
    scalars::{parse_id, parse_ids, DateTime},
    types::{
        content::ChapterNode,
        enums::{GroupReason, GroupRole, GroupStatus},
        group::{
            GroupNode, GroupReportNode, GroupRequestNode, ReviewNode, WaitingFromGroups,
            WorkSuggestionNode,
        },
        pagination::Connection,
    },
};

#[derive(Default)]
pub struct GroupQuery;

#[Object]
impl GroupQuery {
    /// Groups that translate, by name. A `status` requires `groups.manage`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn groups(
        &self,
        ctx: &Context<'_>,
        #[graphql(default, validator(max_length = 80))] search: String,
        status: Option<GroupStatus>,
        #[graphql(default, desc = "Only the ones the viewer follows.")] followed: bool,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<GroupNode>> {
        let page = ctx
            .app()
            .list_groups(
                ctx.actor(),
                &search,
                status.map(Into::into),
                followed,
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, GroupNode))
    }

    /// By `id` or `slug`. `null` when missing, or suspended (except for
    /// `groups.manage`).
    async fn group(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        #[graphql(validator(max_length = 120))] slug: Option<String>,
    ) -> GqlResult<Option<GroupNode>> {
        let app = ctx.app();
        let found = match (id, slug) {
            (Some(id), _) => app.get_group(ctx.actor(), parse_id(&id, "id")?).await,
            (None, Some(slug)) => app.get_group_by_slug(ctx.actor(), &slug).await,
            (None, None) => return Err(invalid("id", "provide id or slug")),
        };
        Ok(found.gql()?.map(GroupNode))
    }

    /// What whoever sends a chapter for a group declares, word for word.
    async fn group_declaration(&self) -> &str {
        domain::group::DECLARATION
    }

    /// Chapters groups sent, the oldest first. Requires `groups.manage`, like
    /// the two below.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn chapters_to_review(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ReviewNode>> {
        let page = ctx
            .app()
            .chapters_to_review(ctx.actor(), PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, ReviewNode))
    }

    /// The ones to answer, the oldest first.
    async fn work_suggestions(&self, ctx: &Context<'_>) -> GqlResult<Vec<WorkSuggestionNode>> {
        let list = ctx.app().work_suggestions(ctx.actor()).await.gql()?;
        Ok(list.into_iter().map(WorkSuggestionNode).collect())
    }

    async fn waiting_from_groups(&self, ctx: &Context<'_>) -> GqlResult<WaitingFromGroups> {
        let w = ctx.app().waiting_from_groups(ctx.actor()).await.gql()?;
        Ok(WaitingFromGroups {
            chapters: w.chapters,
            suggestions: w.suggestions,
            requests: w.requests,
            reports: w.reports,
        })
    }

    /// Requires `groups.manage`.
    async fn group_reports(&self, ctx: &Context<'_>) -> GqlResult<Vec<GroupReportNode>> {
        let list = ctx.app().group_reports(ctx.actor()).await.gql()?;
        Ok(list.into_iter().map(GroupReportNode).collect())
    }

    /// Active groups with two or more takedowns in a year, one of them not seen
    /// to yet (`closeGroupReports`). Requires `groups.manage`.
    async fn groups_taken_down_again(&self, ctx: &Context<'_>) -> GqlResult<Vec<GroupNode>> {
        let list = ctx.app().groups_taken_down_again(ctx.actor()).await.gql()?;
        Ok(list.into_iter().map(GroupNode).collect())
    }

    /// The ones to answer, the oldest first. Requires `groups.manage`.
    async fn group_requests(&self, ctx: &Context<'_>) -> GqlResult<Vec<GroupRequestNode>> {
        let list = ctx.app().group_requests(ctx.actor()).await.gql()?;
        Ok(list.into_iter().map(GroupRequestNode).collect())
    }

    /// The latest one of the viewer.
    async fn my_group_request(&self, ctx: &Context<'_>) -> GqlResult<Option<GroupRequestNode>> {
        let found = ctx.app().my_group_request(ctx.actor()).await.gql()?;
        Ok(found.map(GroupRequestNode))
    }
}

#[derive(InputObject)]
pub struct GroupLinkInput {
    #[graphql(validator(max_length = 40))]
    pub label: String,
    /// Only https.
    #[graphql(validator(max_length = 300))]
    pub url: String,
}

/// Everything that is written about a group: what is left out is cleared.
#[derive(InputObject)]
pub struct GroupInput {
    #[graphql(validator(max_length = 80))]
    pub name: String,
    /// In the address of its page. Empty: made from the name.
    #[graphql(default, validator(max_length = 120))]
    pub slug: String,
    #[graphql(default, validator(max_length = 2000))]
    pub description: String,
    /// Up to 6.
    #[graphql(default, validator(max_items = 6))]
    pub links: Vec<GroupLinkInput>,
    /// Where people give to the group, outside of the site. Only https.
    #[graphql(default, validator(max_length = 300))]
    pub donation_url: String,
}

impl From<GroupInput> for GroupDraft {
    fn from(i: GroupInput) -> Self {
        Self {
            slug: i.slug,
            name: i.name,
            description: i.description,
            links: i
                .links
                .into_iter()
                .map(|l| GroupLink {
                    label: l.label,
                    url: l.url,
                })
                .collect(),
            donation_url: i.donation_url,
        }
    }
}

#[derive(Default)]
pub struct GroupMutation;

#[Object]
impl GroupMutation {
    /// Creates a group or, with `id`, changes it. Requires `groups.manage`;
    /// who leads the group changes all but its name and address.
    async fn save_group(
        &self,
        ctx: &Context<'_>,
        id: Option<ID>,
        input: GroupInput,
    ) -> GqlResult<GroupNode> {
        let id = id.as_ref().map(|id| parse_id(id, "id")).transpose()?;
        let group = ctx.app().save_group(ctx.actor(), id, input.into()).await;
        Ok(GroupNode(group.gql()?))
    }

    /// Suspending requires a `note`. Requires `groups.manage`.
    async fn set_group_status(
        &self,
        ctx: &Context<'_>,
        id: ID,
        status: GroupStatus,
        #[graphql(default, validator(max_length = 1000))] note: String,
    ) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let group = ctx
            .app()
            .set_group_status(ctx.actor(), id, status.into(), &note)
            .await;
        Ok(GroupNode(group.gql()?))
    }

    /// Replaces the picture; without a file, takes it away. For who leads the
    /// group and `groups.manage`.
    async fn set_group_logo(
        &self,
        ctx: &Context<'_>,
        id: ID,
        file: Option<Upload>,
    ) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let file = read_uploads(ctx, file.into_iter().collect())?.pop();
        let group = ctx.app().set_group_logo(ctx.actor(), id, file).await;
        Ok(GroupNode(group.gql()?))
    }

    /// Replaces who is credited in up to 500 chapters, in order. Without
    /// groups, nobody is. Requires `groups.manage`.
    async fn credit_chapters(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_items = 500))] chapter_ids: Vec<ID>,
        #[graphql(validator(max_items = 5))] group_ids: Vec<ID>,
    ) -> GqlResult<Vec<ChapterNode>> {
        let chapters = parse_ids(Some(&chapter_ids), "chapterIds")?;
        let groups = parse_ids(Some(&group_ids), "groupIds")?;
        let list = ctx
            .app()
            .credit_chapters(ctx.actor(), &chapters, &groups)
            .await;
        Ok(list.gql()?.into_iter().map(ChapterNode).collect())
    }

    /// Invites someone by their username; they answer with
    /// `answerGroupInvite`. For who leads the group (members only) and
    /// `groups.manage`.
    async fn invite_to_group(
        &self,
        ctx: &Context<'_>,
        id: ID,
        #[graphql(validator(max_length = 60))] username: String,
        #[graphql(default_with = "GroupRole::Member")] role: GroupRole,
    ) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let group = ctx
            .app()
            .invite_to_group(ctx.actor(), id, &username, role.into())
            .await;
        Ok(GroupNode(group.gql()?))
    }

    /// Answers an invitation of the viewer.
    async fn answer_group_invite(
        &self,
        ctx: &Context<'_>,
        id: ID,
        accept: bool,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .answer_group_invite(ctx.actor(), id, accept)
            .await
            .gql()?;
        Ok(true)
    }

    /// Removes someone or cancels an invitation; without `userId`, the viewer
    /// leaves. Who leads removes members; `groups.manage`, anyone.
    async fn remove_from_group(
        &self,
        ctx: &Context<'_>,
        id: ID,
        user_id: Option<ID>,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        let user = match user_id {
            Some(u) => parse_id(&u, "userId")?,
            None => ctx.actor().require_user().gql()?,
        };
        ctx.app()
            .remove_from_group(ctx.actor(), id, user)
            .await
            .gql()?;
        Ok(true)
    }

    /// Requires `groups.manage`.
    async fn set_group_role(
        &self,
        ctx: &Context<'_>,
        id: ID,
        user_id: ID,
        role: GroupRole,
    ) -> GqlResult<GroupNode> {
        let (id, user) = (parse_id(&id, "id")?, parse_id(&user_id, "userId")?);
        let group = ctx
            .app()
            .set_group_role(ctx.actor(), id, user, role.into())
            .await;
        Ok(GroupNode(group.gql()?))
    }

    /// Whether the viewer appears on the page of the group.
    async fn show_in_group(&self, ctx: &Context<'_>, id: ID, shown: bool) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .show_in_group(ctx.actor(), id, shown)
            .await
            .gql()?;
        Ok(shown)
    }

    /// Says which works the group translates: its people only touch chapters
    /// of these. Requires `groups.manage`.
    async fn assign_group_works(
        &self,
        ctx: &Context<'_>,
        id: ID,
        #[graphql(validator(max_items = 100))] work_ids: Vec<ID>,
        #[graphql(default = true)] assigned: bool,
    ) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let works = parse_ids(Some(&work_ids), "workIds")?;
        let group = ctx
            .app()
            .assign_group_works(ctx.actor(), id, &works, assigned)
            .await;
        Ok(GroupNode(group.gql()?))
    }

    /// Sends a draft of the viewer's group to be published, declaring what
    /// `groupDeclaration` says. It waits for a review; from a trusted group it
    /// goes out now, or `at` the time chosen.
    async fn submit_chapter(
        &self,
        ctx: &Context<'_>,
        id: ID,
        authorized: bool,
        at: Option<DateTime>,
    ) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        let ch = ctx.app().submit_chapter(ctx.actor(), id, authorized, at);
        Ok(ChapterNode(ch.await.gql()?))
    }

    /// Takes back what waits for a review, to change it.
    async fn withdraw_chapter(&self, ctx: &Context<'_>, id: ID) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        let ch = ctx.app().withdraw_chapter(ctx.actor(), id).await;
        Ok(ChapterNode(ch.gql()?))
    }

    /// Approving publishes it, or schedules it for the date the group asked;
    /// returning needs a `note`, which the group reads. Requires `groups.manage`.
    async fn review_chapter(
        &self,
        ctx: &Context<'_>,
        id: ID,
        approve: bool,
        #[graphql(default, validator(max_length = 1000))] note: String,
    ) -> GqlResult<ChapterNode> {
        let id = parse_id(&id, "id")?;
        let ch = ctx.app().review_chapter(ctx.actor(), id, approve, &note);
        Ok(ChapterNode(ch.await.gql()?))
    }

    /// Requires `groups.manage`.
    async fn set_group_limits(
        &self,
        ctx: &Context<'_>,
        id: ID,
        trusted: bool,
        max_megabytes: i32,
        max_chapters_day: i32,
    ) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let group = ctx
            .app()
            .set_group_limits(ctx.actor(), id, trusted, max_megabytes, max_chapters_day)
            .await;
        Ok(GroupNode(group.gql()?))
    }

    /// Asks for a work the group would like to translate. For its people.
    async fn suggest_work(
        &self,
        ctx: &Context<'_>,
        id: ID,
        #[graphql(validator(max_length = 300))] title: String,
        #[graphql(default, validator(max_length = 300))] link: String,
        #[graphql(default, validator(max_length = 1000))] note: String,
    ) -> GqlResult<WorkSuggestionNode> {
        let id = parse_id(&id, "id")?;
        let made = ctx
            .app()
            .suggest_work(ctx.actor(), id, &title, &link, &note)
            .await;
        Ok(WorkSuggestionNode(made.gql()?))
    }

    /// With `workId`, accepts it and lets the group translate that work.
    /// Without it, refuses, with an `answer`. Requires `groups.manage`.
    async fn answer_work_suggestion(
        &self,
        ctx: &Context<'_>,
        id: ID,
        work_id: Option<ID>,
        #[graphql(default, validator(max_length = 1000))] answer: String,
    ) -> GqlResult<WorkSuggestionNode> {
        let id = parse_id(&id, "id")?;
        let work = work_id
            .as_ref()
            .map(|w| parse_id(w, "workId"))
            .transpose()?;
        let made = ctx
            .app()
            .answer_work_suggestion(ctx.actor(), id, work, &answer)
            .await;
        Ok(WorkSuggestionNode(made.gql()?))
    }

    /// Who follows hears of every new chapter of the group.
    async fn follow_group(&self, ctx: &Context<'_>, id: ID, follow: bool) -> GqlResult<GroupNode> {
        let id = parse_id(&id, "id")?;
        let group = ctx.app().follow_group(ctx.actor(), id, follow).await;
        Ok(GroupNode(group.gql()?))
    }

    async fn report_group(
        &self,
        ctx: &Context<'_>,
        id: ID,
        reason: GroupReason,
        #[graphql(default, validator(max_length = 500))] details: String,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        let app = ctx.app();
        app.report_group(ctx.actor(), id, reason.into(), &details)
            .await
            .gql()?;
        Ok(true)
    }

    /// Everything said of the group, and its takedowns, were seen to. Requires `groups.manage`.
    async fn close_group_reports(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().close_group_reports(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// Whether readers can ask for a group (`siteParts.groupRequests`).
    /// Requires `groups.manage`.
    async fn open_group_requests(&self, ctx: &Context<'_>, open: bool) -> GqlResult<bool> {
        ctx.app()
            .open_group_requests(ctx.actor(), open)
            .await
            .gql()?;
        Ok(open)
    }

    /// Asks for a group of the viewer. One at a time.
    async fn request_group(
        &self,
        ctx: &Context<'_>,
        #[graphql(validator(max_length = 80))] name: String,
        #[graphql(default, validator(max_length = 300))] link: String,
        #[graphql(validator(max_length = 1000))] note: String,
    ) -> GqlResult<GroupRequestNode> {
        let made = ctx.app().request_group(ctx.actor(), &name, &link, &note);
        Ok(GroupRequestNode(made.await.gql()?))
    }

    /// Accepting makes the group, led by who asked, and returns it; refusing
    /// needs an `answer`. Requires `groups.manage`.
    async fn answer_group_request(
        &self,
        ctx: &Context<'_>,
        id: ID,
        accept: bool,
        #[graphql(default, validator(max_length = 1000))] answer: String,
    ) -> GqlResult<Option<GroupNode>> {
        let id = parse_id(&id, "id")?;
        let group = ctx
            .app()
            .answer_group_request(ctx.actor(), id, accept, &answer)
            .await;
        Ok(group.gql()?.map(GroupNode))
    }
}
