use application::billing::{Courtesy, Offer, Sale, Subscription, Totals};
use async_graphql::{SimpleObject, ID};
use domain::billing::{BillingSettings, Order, Plan, REGRET_DAYS, TERMS_VERSION};

use super::enums::OrderStatus;
use crate::scalars::{id_of, DateTime};

/// A period of access for a price.
#[derive(SimpleObject)]
#[graphql(name = "Plan")]
pub struct PlanNode {
    pub id: ID,
    pub name: String,
    pub days: i32,
    pub price_cents: i32,
    /// On sale.
    pub is_active: bool,
}

impl From<Plan> for PlanNode {
    fn from(p: Plan) -> Self {
        Self {
            id: id_of(p.id),
            name: p.name,
            days: p.days,
            price_cents: p.price_cents,
            is_active: p.is_active,
        }
    }
}

/// Who sells, as buyers have the right to know.
#[derive(SimpleObject)]
pub struct Seller {
    pub name: String,
    /// CPF or CNPJ.
    pub document: String,
    pub address: String,
    pub email: String,
}

impl From<BillingSettings> for Seller {
    fn from(s: BillingSettings) -> Self {
        Self {
            name: s.seller_name,
            document: s.seller_document,
            address: s.seller_address,
            email: s.seller_email,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "Offer")]
pub struct OfferNode {
    /// Subscriptions are being sold.
    pub open: bool,
    /// Payments are pretended: no money moves.
    pub test: bool,
    pub plans: Vec<PlanNode>,
    pub seller: Option<Seller>,
    pub terms_version: &'static str,
    /// Days to give up and get everything back.
    pub regret_days: i64,
}

impl From<Offer> for OfferNode {
    fn from(o: Offer) -> Self {
        Self {
            open: o.open,
            test: o.test,
            plans: o.plans.into_iter().map(Into::into).collect(),
            seller: o.seller.map(Into::into),
            terms_version: TERMS_VERSION,
            regret_days: REGRET_DAYS,
        }
    }
}

/// A purchase, with what was sold at the time.
#[derive(SimpleObject)]
#[graphql(name = "Order")]
pub struct OrderNode {
    pub id: ID,
    pub plan_name: String,
    pub days: i32,
    pub price_cents: i32,
    pub status: OrderStatus,
    /// Made by the automatic renewal.
    pub is_renewal: bool,
    /// Where to pay, while open.
    pub checkout_url: Option<String>,
    pub expires_at: DateTime,
    pub created_at: DateTime,
    pub paid_at: Option<DateTime>,
    pub refunded_at: Option<DateTime>,
    /// The buyer can still give up and get everything back.
    pub can_regret: bool,
}

impl From<Order> for OrderNode {
    fn from(o: Order) -> Self {
        let open = o.status == domain::billing::OrderStatus::Open;
        Self {
            can_regret: o.can_regret(chrono::Utc::now()),
            id: id_of(o.id),
            plan_name: o.plan_name,
            days: o.days,
            price_cents: o.price_cents,
            status: o.status.into(),
            is_renewal: o.is_renewal,
            checkout_url: o.checkout_url.filter(|_| open),
            expires_at: o.expires_at,
            created_at: o.created_at,
            paid_at: o.paid_at,
            refunded_at: o.refunded_at,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "ReaderSubscription")]
pub struct SubscriptionNode {
    /// `null`: no access now.
    pub access_until: Option<DateTime>,
    /// The next charge is made by itself for this plan.
    pub renewal: Option<PlanNode>,
    pub orders: Vec<OrderNode>,
}

impl From<Subscription> for SubscriptionNode {
    fn from(s: Subscription) -> Self {
        Self {
            access_until: s.access_until,
            renewal: s.renewal.map(Into::into),
            orders: s.orders.into_iter().map(Into::into).collect(),
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "BillingSettings")]
pub struct BillingSettingsNode {
    pub sales_enabled: bool,
    pub seller: Seller,
}

impl From<BillingSettings> for BillingSettingsNode {
    fn from(s: BillingSettings) -> Self {
        Self {
            sales_enabled: s.sales_enabled,
            seller: s.into(),
        }
    }
}

#[derive(SimpleObject)]
pub struct BillingTotals {
    /// People reading as subscribers now, and how many by courtesy only.
    pub subscribers: i64,
    pub courtesies: i64,
    pub renewing: i64,
    /// In the last 30 days.
    pub sales: i64,
    pub received_cents: i64,
    pub refunded_cents: i64,
    /// Refunds the provider has not done yet.
    pub refunding: i64,
}

impl From<Totals> for BillingTotals {
    fn from(t: Totals) -> Self {
        Self {
            subscribers: t.subscribers,
            courtesies: t.courtesies,
            renewing: t.renewing,
            sales: t.sales,
            received_cents: t.received_cents,
            refunded_cents: t.refunded_cents,
            refunding: t.refunding,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "Sale")]
pub struct SaleNode {
    pub order: OrderNode,
    /// `null`: the account was deleted.
    pub username: Option<String>,
    /// Number of the payment at the provider.
    pub payment: Option<String>,
    pub refund_reason: Option<String>,
}

impl From<Sale> for SaleNode {
    fn from(s: Sale) -> Self {
        Self {
            username: s.username,
            payment: s.order.payment_ref.clone(),
            refund_reason: s.order.refund_reason.clone(),
            order: s.order.into(),
        }
    }
}

/// Access given for free.
#[derive(SimpleObject)]
#[graphql(name = "Courtesy")]
pub struct CourtesyNode {
    pub id: ID,
    pub user_id: ID,
    pub username: String,
    pub note: String,
    pub granted_by: Option<String>,
    pub starts_at: DateTime,
    pub ends_at: DateTime,
}

impl From<Courtesy> for CourtesyNode {
    fn from(c: Courtesy) -> Self {
        Self {
            id: id_of(c.id),
            user_id: id_of(c.user_id),
            username: c.username,
            note: c.note,
            granted_by: c.granted_by,
            starts_at: c.starts_at,
            ends_at: c.ends_at,
        }
    }
}
