use async_graphql::{Object, ID};

use crate::scalars::{id_of, DateTime};

/// A genre, category or tag.
pub struct TermNode(pub domain::catalog::Term);

#[Object(name = "Term")]
impl TermNode {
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
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn updated_at(&self) -> DateTime {
        self.0.updated_at
    }
    async fn deleted_at(&self) -> Option<DateTime> {
        self.0.deleted_at
    }
}

/// A person credited as author and/or artist.
pub struct CreatorNode(pub domain::catalog::Creator);

#[Object(name = "Creator")]
impl CreatorNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn slug(&self) -> &str {
        &self.0.slug
    }
    async fn name(&self) -> &str {
        &self.0.name
    }
    async fn alt_names(&self) -> &[String] {
        &self.0.alt_names
    }
    async fn bio(&self) -> &str {
        &self.0.bio
    }
    async fn deleted_at(&self) -> Option<DateTime> {
        self.0.deleted_at
    }
}
