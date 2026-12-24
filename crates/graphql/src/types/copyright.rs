use async_graphql::{Object, ID};
use domain::copyright::Claim;

use super::enums::{ClaimRole, ClaimStatus};
use crate::scalars::{id_of, DateTime};

/// A request to take content down. Only who has `copyright.manage` sees it.
pub struct ClaimNode(pub Claim);

#[Object(name = "CopyrightClaim")]
impl ClaimNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn number(&self) -> i64 {
        self.0.number
    }
    async fn claimant(&self) -> &str {
        &self.0.claimant
    }
    async fn email(&self) -> &str {
        &self.0.email
    }
    async fn role(&self) -> ClaimRole {
        self.0.role.into()
    }
    /// Whom a representative speaks for.
    async fn holder(&self) -> &str {
        &self.0.holder
    }
    /// `null` once the work was erased.
    async fn work_id(&self) -> Option<ID> {
        self.0.work_id.map(id_of)
    }
    async fn work_title(&self) -> &str {
        &self.0.work_title
    }
    /// As the person wrote them; empty for the whole work.
    async fn chapters(&self) -> &str {
        &self.0.chapters
    }
    async fn chapter_count(&self) -> usize {
        self.0.chapter_ids.len()
    }
    async fn proof(&self) -> &str {
        &self.0.proof
    }
    async fn status(&self) -> ClaimStatus {
        self.0.status.into()
    }
    async fn created_at(&self) -> DateTime {
        self.0.created_at
    }
    async fn due_at(&self) -> Option<DateTime> {
        self.0.due_at
    }
    async fn decided_at(&self) -> Option<DateTime> {
        self.0.decided_at
    }
    async fn answer(&self) -> &str {
        &self.0.answer
    }
    /// Empty after a decision: its e-mail could not be sent.
    async fn answered_at(&self) -> Option<DateTime> {
        self.0.answered_at
    }
    async fn contest(&self) -> &str {
        &self.0.contest
    }
    /// Who published it disagrees and waits for an answer.
    async fn contested(&self) -> bool {
        self.0.is_contested()
    }
}

/// What who publishes knows about a takedown: nothing about who asked.
pub struct TakedownNode(pub Claim);

#[Object(name = "Takedown")]
impl TakedownNode {
    async fn id(&self) -> ID {
        id_of(self.0.id)
    }
    async fn number(&self) -> i64 {
        self.0.number
    }
    /// Empty for the whole work.
    async fn chapters(&self) -> &str {
        &self.0.chapters
    }
    async fn decided_at(&self) -> Option<DateTime> {
        self.0.decided_at
    }
    async fn contest(&self) -> &str {
        &self.0.contest
    }
    async fn contested_at(&self) -> Option<DateTime> {
        self.0.contested_at
    }
    /// The answer to the contest: it stays down.
    async fn contest_answer(&self) -> Option<&str> {
        self.0.settled_at.map(|_| self.0.answer.as_str())
    }
}
