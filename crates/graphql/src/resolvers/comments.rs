use application::comments::CommentView;
use application::{comments as app, PageRequest};
use async_graphql::{Context, InputObject, Object, ID};
use domain::comment::CommentPlace;

use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    scalars::{id_of, parse_id},
    types::{
        comment::{
            CommentAuthor, CommentNode, CommentQueueStatus, CommentReasonCount,
            CommentSettingsNode, CommentSpaceNode, CommentlessWork, ModeratedComment,
            ModerationAction, OwnSuspension,
        },
        enums::CommentReason,
        pagination::Connection,
    },
};

/// A conversation is on a chapter or on a list: exactly one of the two.
fn place(chapter: Option<&ID>, list: Option<&ID>) -> GqlResult<CommentPlace> {
    match (chapter, list) {
        (Some(c), None) => Ok(CommentPlace::Chapter(parse_id(c, "chapterId")?)),
        (None, Some(l)) => Ok(CommentPlace::List(parse_id(l, "listId")?)),
        _ => Err(application::AppError::validation(
            "chapterId",
            "send either chapterId or listId",
        ))
        .gql(),
    }
}

fn node(ctx: &Context<'_>, view: CommentView) -> CommentNode {
    CommentNode {
        view,
        viewer: ctx.actor().user_id,
    }
}

async fn settings(ctx: &Context<'_>) -> GqlResult<CommentSettingsNode> {
    let s = ctx.app().comment_settings(ctx.actor()).await.gql()?;
    Ok(CommentSettingsNode {
        enabled: s.enabled,
        banned_words: s.banned_words,
        suspensions: s.suspensions.into_iter().map(Into::into).collect(),
        disabled_works: s
            .disabled_works
            .into_iter()
            .map(|(id, title)| CommentlessWork {
                id: id_of(id),
                title,
            })
            .collect(),
    })
}

#[derive(Default)]
pub struct CommentQuery;

#[Object]
impl CommentQuery {
    /// Whether the chapter or list takes comments, how many it has and whether the
    /// viewer may write.
    async fn comment_space(
        &self,
        ctx: &Context<'_>,
        chapter_id: Option<ID>,
        list_id: Option<ID>,
    ) -> GqlResult<CommentSpaceNode> {
        let at = place(chapter_id.as_ref(), list_id.as_ref())?;
        let s = ctx.app().comment_space(ctx.actor(), at).await.gql()?;
        Ok(CommentSpaceNode {
            enabled: s.enabled,
            count: s.count,
            suspension: s.suspension.map(|s| OwnSuspension { until: s.until }),
        })
    }

    /// Comments of a chapter or list, newest first. `totalCount` leaves replies out.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn comments(
        &self,
        ctx: &Context<'_>,
        chapter_id: Option<ID>,
        list_id: Option<ID>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<CommentNode>> {
        let at = place(chapter_id.as_ref(), list_id.as_ref())?;
        let page = ctx
            .app()
            .comments_at(ctx.actor(), at, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, |v| node(ctx, v)))
    }

    /// `null` when it is not in sight.
    async fn comment(&self, ctx: &Context<'_>, id: ID) -> GqlResult<Option<CommentNode>> {
        let id = parse_id(&id, "id")?;
        let v = ctx.app().comment(ctx.actor(), id).await.gql()?;
        Ok(v.map(|v| node(ctx, v)))
    }

    /// Answers to a comment, oldest first.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn comment_replies(
        &self,
        ctx: &Context<'_>,
        comment_id: ID,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<CommentNode>> {
        let id = parse_id(&comment_id, "commentId")?;
        let page = ctx
            .app()
            .comment_replies(ctx.actor(), id, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, |v| node(ctx, v)))
    }

    /// Comments waiting for a decision, the oldest first, or the hidden ones,
    /// the latest first. Requires `comments.moderate`.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn comment_queue(
        &self,
        ctx: &Context<'_>,
        #[graphql(default_with = "CommentQueueStatus::Pending")] status: CommentQueueStatus,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ModeratedComment>> {
        let page = ctx
            .app()
            .comment_queue(
                ctx.actor(),
                status == CommentQueueStatus::Hidden,
                PageRequest::new(first, after),
            )
            .await
            .gql()?;
        Ok(Connection::from_page(page, |(q, reports)| {
            let c = q.comment;
            ModeratedComment {
                id: id_of(c.id),
                version: c.version,
                spoiler: c.spoiler,
                hidden: c.hidden_at.is_some(),
                is_reply: c.parent_id.is_some(),
                created_at: c.created_at,
                edited_at: c.edited_at,
                body: c.body,
                words: c.words,
                reports: reports
                    .into_iter()
                    .map(|(reason, count)| CommentReasonCount {
                        reason: reason.into(),
                        count,
                    })
                    .collect(),
                author: match (c.user_id, q.display_name, q.username) {
                    (Some(id), Some(display_name), Some(username)) => Some(CommentAuthor {
                        id: id_of(id),
                        display_name,
                        username,
                        suspended: q.suspended,
                    }),
                    _ => None,
                },
                chapter_id: c.chapter_id.map(id_of),
                chapter_display_number: q.chapter_number.map(domain::content::display_number),
                chapter_title: q.chapter_title,
                work_id: c.work_id.map(id_of),
                work_title: q.work_title,
                work_comments_enabled: q.work_enabled,
                list_id: c.list_id.map(id_of),
                list_title: q.list_title,
            }
        }))
    }

    /// Requires `comments.moderate`.
    async fn pending_comment_count(&self, ctx: &Context<'_>) -> GqlResult<i64> {
        ctx.app().pending_comment_count(ctx.actor()).await.gql()
    }

    /// Requires `comments.moderate`.
    async fn comment_settings(&self, ctx: &Context<'_>) -> GqlResult<CommentSettingsNode> {
        settings(ctx).await
    }

    /// Whether comments are on in a work (the site setting comes on top).
    /// Requires `comments.moderate`.
    async fn work_comments_enabled(&self, ctx: &Context<'_>, work_id: ID) -> GqlResult<bool> {
        let id = parse_id(&work_id, "workId")?;
        ctx.app().work_comments_enabled(ctx.actor(), id).await.gql()
    }
}

#[derive(InputObject)]
pub struct CommentInput {
    /// Either the chapter or the list.
    pub chapter_id: Option<ID>,
    pub list_id: Option<ID>,
    /// The comment being answered; replies cannot be answered.
    pub parent_id: Option<ID>,
    /// Plain text, up to 1000 characters.
    pub body: String,
    #[graphql(default)]
    pub spoiler: bool,
}

#[derive(Default)]
pub struct CommentMutation;

#[Object]
impl CommentMutation {
    /// Published at once. Fails with `CONFLICT` where comments are off and
    /// `FORBIDDEN` while the viewer is suspended.
    async fn add_comment(&self, ctx: &Context<'_>, input: CommentInput) -> GqlResult<CommentNode> {
        let input = app::CommentInput {
            place: place(input.chapter_id.as_ref(), input.list_id.as_ref())?,
            parent_id: input
                .parent_id
                .map(|p| parse_id(&p, "parentId"))
                .transpose()?,
            body: input.body,
            spoiler: input.spoiler,
        };
        let v = ctx.app().add_comment(ctx.actor(), input).await.gql()?;
        Ok(node(ctx, v))
    }

    /// Only the author.
    async fn edit_comment(
        &self,
        ctx: &Context<'_>,
        id: ID,
        body: String,
        spoiler: bool,
    ) -> GqlResult<CommentNode> {
        let id = parse_id(&id, "id")?;
        let v = ctx
            .app()
            .edit_comment(ctx.actor(), id, &body, spoiler)
            .await
            .gql()?;
        Ok(node(ctx, v))
    }

    /// Only the author. The text is erased; replies stay.
    async fn delete_comment(&self, ctx: &Context<'_>, id: ID) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app().delete_comment(ctx.actor(), id).await.gql()?;
        Ok(true)
    }

    /// Asks the moderators to look at a comment of someone else.
    async fn report_comment(
        &self,
        ctx: &Context<'_>,
        id: ID,
        reason: CommentReason,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .report_comment(ctx.actor(), id, reason.into())
            .await
            .gql()?;
        Ok(true)
    }

    /// Decides about a comment; `CONFLICT` when its text changed since
    /// `version`. Requires `comments.moderate`.
    async fn moderate_comment(
        &self,
        ctx: &Context<'_>,
        id: ID,
        version: i32,
        action: ModerationAction,
    ) -> GqlResult<bool> {
        let id = parse_id(&id, "id")?;
        ctx.app()
            .moderate_comment(ctx.actor(), id, version, action.into())
            .await
            .gql()?;
        Ok(true)
    }

    /// Turns comments on or off in a work or, without `workId`, in the whole
    /// site. What was written comes back when they are on again. Requires
    /// `comments.moderate`.
    async fn set_comments_enabled(
        &self,
        ctx: &Context<'_>,
        work_id: Option<ID>,
        enabled: bool,
    ) -> GqlResult<bool> {
        let work = work_id.map(|w| parse_id(&w, "workId")).transpose()?;
        ctx.app()
            .set_comments_enabled(ctx.actor(), work, enabled)
            .await
            .gql()?;
        Ok(enabled)
    }

    /// Comments with this word or expression enter the queue from now on.
    /// Requires `comments.moderate`.
    async fn add_banned_word(
        &self,
        ctx: &Context<'_>,
        word: String,
    ) -> GqlResult<CommentSettingsNode> {
        ctx.app().add_banned_word(ctx.actor(), &word).await.gql()?;
        settings(ctx).await
    }

    /// Requires `comments.moderate`.
    async fn remove_banned_word(
        &self,
        ctx: &Context<'_>,
        word: String,
    ) -> GqlResult<CommentSettingsNode> {
        ctx.app()
            .remove_banned_word(ctx.actor(), &word)
            .await
            .gql()?;
        settings(ctx).await
    }

    /// Stops a person from commenting for `days` or, without it, until
    /// lifted. Requires `comments.moderate`; moderators cannot be suspended.
    async fn suspend_commenter(
        &self,
        ctx: &Context<'_>,
        user_id: ID,
        days: Option<i32>,
        #[graphql(default)] reason: String,
    ) -> GqlResult<bool> {
        let id = parse_id(&user_id, "userId")?;
        ctx.app()
            .suspend_commenter(ctx.actor(), id, days, &reason)
            .await
            .gql()?;
        Ok(true)
    }

    /// Requires `comments.moderate`.
    async fn unsuspend_commenter(&self, ctx: &Context<'_>, user_id: ID) -> GqlResult<bool> {
        let id = parse_id(&user_id, "userId")?;
        ctx.app().unsuspend_commenter(ctx.actor(), id).await.gql()?;
        Ok(true)
    }
}
