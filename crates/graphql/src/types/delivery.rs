use application::deliveries::{DeliveryOptions, DeliveryOverview, Problem};
use async_graphql::{SimpleObject, ID};

use super::enums::{DeliveryStatus, NotificationChannel};
use crate::scalars::{id_of, DateTime};

/// Where the viewer can get notices besides the bell.
#[derive(SimpleObject)]
#[graphql(name = "DeliveryOptions")]
pub struct DeliveryOptionsNode {
    /// `applicationServerKey` of the browser. `null`: push is off in the site.
    pub push_public_key: Option<String>,
    /// This session gets push messages.
    pub push_here: bool,
    pub email_available: bool,
    /// The digest only goes to a confirmed address.
    pub email_confirmed: bool,
}

impl From<DeliveryOptions> for DeliveryOptionsNode {
    fn from(o: DeliveryOptions) -> Self {
        Self {
            push_public_key: o.push_public_key,
            push_here: o.push_here,
            email_available: o.email_available,
            email_confirmed: o.email_confirmed,
        }
    }
}

#[derive(SimpleObject)]
pub struct DeliveryTotal {
    pub channel: NotificationChannel,
    pub status: DeliveryStatus,
    pub count: i64,
}

#[derive(SimpleObject)]
#[graphql(name = "DeliveryOverview")]
pub struct DeliveryOverviewNode {
    /// Configured in this site.
    pub push_available: bool,
    pub email_available: bool,
    /// Browsers with push on.
    pub browsers: i64,
    /// People who get the digest.
    pub readers: i64,
    /// Push messages and e-mails of the last 7 days.
    pub totals: Vec<DeliveryTotal>,
}

impl From<DeliveryOverview> for DeliveryOverviewNode {
    fn from(o: DeliveryOverview) -> Self {
        Self {
            push_available: o.push_available,
            email_available: o.email_available,
            browsers: o.browsers,
            readers: o.readers,
            totals: o
                .totals
                .into_iter()
                .map(|(channel, status, count)| DeliveryTotal {
                    channel: channel.into(),
                    status: status.into(),
                    count,
                })
                .collect(),
        }
    }
}

/// Something that failed, or waits for another attempt.
#[derive(SimpleObject)]
pub struct DeliveryProblem {
    pub id: ID,
    pub user_id: ID,
    pub username: String,
    pub channel: NotificationChannel,
    pub status: DeliveryStatus,
    pub attempts: i32,
    /// From the mail server or push service, without the address.
    pub error: String,
    pub created_at: DateTime,
    /// The next attempt, while pending.
    pub next_attempt_at: Option<DateTime>,
}

impl From<Problem> for DeliveryProblem {
    fn from(p: Problem) -> Self {
        let pending = p.status == domain::notification::DeliveryStatus::Pending;
        Self {
            id: id_of(p.id),
            user_id: id_of(p.user_id),
            username: p.username,
            channel: p.channel.into(),
            status: p.status.into(),
            attempts: p.attempts,
            error: p.error,
            created_at: p.created_at,
            next_attempt_at: pending.then_some(p.next_at),
        }
    }
}
