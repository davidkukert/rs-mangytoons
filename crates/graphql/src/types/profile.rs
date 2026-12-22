use application::{
    profiles::{PersonRef, ProfileInput, Relation},
    PageRequest,
};
use async_graphql::{Context, InputObject, Object, OneofObject, SimpleObject, ID};
use domain::profile::Profile;

use super::{
    comment::{CommentAuthor, CommentReasonCount},
    pagination::Connection,
    reading_list::{ReadingListNode, ReadingListState},
};
use crate::{
    context::CtxExt,
    error::{GqlResult, ResultExt},
    loaders::{load_err, OpenProfileKey},
    scalars::{id_of, parse_id, DateTime},
};

/// Id of the page of an account, while anyone can open it.
pub async fn open_profile(ctx: &Context<'_>, user: uuid::Uuid) -> GqlResult<Option<ID>> {
    let id = ctx
        .loaders()
        .catalog
        .load_one(OpenProfileKey(user))
        .await
        .map_err(load_err)?;
    Ok(id.map(id_of))
}

/// `relation` is unknown in lists of pages, where nothing depends on it.
pub struct ProfileNode {
    pub profile: Profile,
    pub relation: Relation,
}

/// The page a person chose to have. Never shows the e-mail, the user name or
/// what they read.
#[Object(name = "Profile")]
impl ProfileNode {
    async fn id(&self) -> ID {
        id_of(self.profile.id)
    }
    async fn name(&self) -> &str {
        &self.profile.name
    }
    async fn bio(&self) -> &str {
        &self.profile.bio
    }
    /// When the account was made; `null` when the person does not show it.
    async fn since(&self) -> Option<DateTime> {
        self.profile.show_since.then_some(self.profile.since)
    }
    async fn follower_count(&self) -> i64 {
        self.profile.follower_count
    }
    /// The person shows their public lists here.
    async fn shows_lists(&self) -> bool {
        self.profile.show_lists
    }
    /// Public lists, the latest published first.
    #[graphql(complexity = "first.unwrap_or(20).clamp(1, 100) as usize * child_complexity")]
    async fn lists(
        &self,
        ctx: &Context<'_>,
        first: Option<i32>,
        after: Option<String>,
    ) -> GqlResult<Connection<ReadingListNode>> {
        let page = ctx
            .app()
            .lists_of_profile(&self.profile, PageRequest::new(first, after))
            .await
            .gql()?;
        Ok(Connection::from_page(page, ReadingListNode))
    }
    #[graphql(name = "mine")]
    async fn is_mine(&self, ctx: &Context<'_>) -> bool {
        ctx.actor().user_id == Some(self.profile.user_id)
    }
    /// Others can open it now.
    async fn listed(&self) -> bool {
        self.profile.listed
    }
    async fn following(&self) -> bool {
        self.relation.following
    }
    /// The viewer blocked this person.
    async fn blocked(&self) -> bool {
        self.relation.blocked
    }
    /// The viewer already reported it as it is now.
    async fn reported(&self) -> bool {
        self.relation.reported
    }
}

/// The viewer's own page and its settings.
#[derive(SimpleObject)]
pub struct MyProfile {
    /// `null` until it is saved for the first time.
    pub id: Option<ID>,
    pub state: ReadingListState,
    pub is_public: bool,
    pub bio: String,
    pub show_lists: bool,
    pub show_since: bool,
    pub follower_count: i64,
}

impl From<Option<Profile>> for MyProfile {
    fn from(p: Option<Profile>) -> Self {
        match p {
            Some(p) => Self {
                id: Some(id_of(p.id)),
                state: p.state().into(),
                is_public: p.is_public,
                bio: p.bio,
                show_lists: p.show_lists,
                show_since: p.show_since,
                follower_count: p.follower_count,
            },
            None => Self {
                id: None,
                state: ReadingListState::Private,
                is_public: false,
                bio: String::new(),
                show_lists: true,
                show_since: false,
                follower_count: 0,
            },
        }
    }
}

#[derive(InputObject)]
pub struct SaveProfileInput {
    pub is_public: bool,
    /// Plain text, up to 300 characters.
    pub bio: String,
    pub show_lists: bool,
    pub show_since: bool,
}

impl From<SaveProfileInput> for ProfileInput {
    fn from(i: SaveProfileInput) -> Self {
        Self {
            is_public: i.is_public,
            bio: i.bio,
            show_lists: i.show_lists,
            show_since: i.show_since,
        }
    }
}

/// Someone, by what the viewer sees of them.
#[derive(OneofObject)]
pub enum PersonInput {
    ProfileId(ID),
    /// Who wrote the comment.
    CommentId(ID),
    /// Who made the list.
    ListId(ID),
}

impl PersonInput {
    pub fn parse(&self) -> GqlResult<PersonRef> {
        Ok(match self {
            Self::ProfileId(id) => PersonRef::Profile(parse_id(id, "profileId")?),
            Self::CommentId(id) => PersonRef::Comment(parse_id(id, "commentId")?),
            Self::ListId(id) => PersonRef::List(parse_id(id, "listId")?),
        })
    }
}

/// A person the viewer blocked.
#[derive(SimpleObject)]
pub struct BlockedPerson {
    /// Of the block; see `unblock`.
    pub id: ID,
    /// `null` when the account was removed.
    pub name: Option<String>,
    pub created_at: DateTime,
}

/// A page as moderators see it.
#[derive(SimpleObject)]
pub struct ModeratedProfile {
    pub id: ID,
    /// Send it back with the decision.
    pub version: i32,
    pub name: String,
    pub bio: String,
    pub hidden: bool,
    /// Not public until someone approves it.
    pub awaits_approval: bool,
    pub updated_at: DateTime,
    /// Banned words found in the texts.
    pub words: Vec<String>,
    /// Open reports, by reason.
    pub reports: Vec<CommentReasonCount>,
    pub author: CommentAuthor,
}
