use application::{
    billing::{Courtesy, Offer, Sale, Subscription, Totals},
    coins::{CoinEntry, OpenedChapter, Wallet},
};
use async_graphql::{SimpleObject, ID};
use domain::billing::{
    Balance, BillingSettings, CoinPackage, Order, PaidChapters, Plan, REGRET_DAYS,
};

use super::{
    enums::{CoinEntryKind, OrderStatus},
    pagination::Connection,
};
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

/// Coins for a price.
#[derive(SimpleObject)]
#[graphql(name = "CoinPackage")]
pub struct CoinPackageNode {
    pub id: ID,
    pub name: String,
    pub coins: i32,
    pub price_cents: i32,
    /// On sale.
    pub is_active: bool,
}

impl From<CoinPackage> for CoinPackageNode {
    fn from(p: CoinPackage) -> Self {
        Self {
            id: id_of(p.id),
            name: p.name,
            coins: p.coins,
            price_cents: p.price_cents,
            is_active: p.is_active,
        }
    }
}

/// Coins of a person. Below zero when the money of a purchase went back after
/// they were used.
#[derive(SimpleObject)]
#[graphql(name = "CoinBalance")]
pub struct BalanceNode {
    pub total: i64,
    pub bought: i64,
    pub given: i64,
}

impl From<Balance> for BalanceNode {
    fn from(b: Balance) -> Self {
        Self {
            total: b.total(),
            bought: b.bought,
            given: b.given,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "Wallet")]
pub struct WalletNode {
    pub balance: BalanceNode,
    /// Purchases of coins.
    pub orders: Vec<OrderNode>,
}

impl From<Wallet> for WalletNode {
    fn from(w: Wallet) -> Self {
        Self {
            balance: w.balance.into(),
            orders: w.orders.into_iter().map(Into::into).collect(),
        }
    }
}

/// A line of the statement of someone.
#[derive(SimpleObject)]
#[graphql(name = "CoinEntry")]
pub struct CoinEntryNode {
    pub id: ID,
    pub kind: CoinEntryKind,
    /// Below zero when they left.
    pub coins: i32,
    pub note: String,
    pub created_at: DateTime,
    /// The package, in purchases and refunds.
    pub item: Option<String>,
    pub chapter_id: Option<ID>,
    pub display_number: Option<String>,
    pub work_title: Option<String>,
    /// Who of the team made it; only in the panel.
    pub made_by: Option<String>,
}

impl From<CoinEntry> for CoinEntryNode {
    fn from(e: CoinEntry) -> Self {
        Self {
            id: id_of(e.id),
            kind: e.kind.into(),
            coins: e.coins,
            note: e.note,
            created_at: e.created_at,
            item: e.item,
            chapter_id: e.chapter_id.map(id_of),
            display_number: e.chapter_number.map(domain::content::display_number),
            work_title: e.work_title,
            made_by: e.made_by,
        }
    }
}

/// What the team sees of the coins of a person.
#[derive(SimpleObject)]
pub struct ReaderCoins {
    pub balance: BalanceNode,
    pub entries: Connection<CoinEntryNode>,
}

/// How the new chapters of a work are sold.
#[derive(SimpleObject)]
#[graphql(name = "PaidChapters")]
pub struct PaidChaptersNode {
    /// Free for everyone after these days (`null`: when someone frees them).
    pub days: Option<i32>,
    /// Price of each one (`null`: only for subscribers).
    pub coins: Option<i32>,
}

impl From<PaidChapters> for PaidChaptersNode {
    fn from(p: PaidChapters) -> Self {
        Self {
            days: p.days,
            coins: p.coins,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "OpenedChapter")]
pub struct OpenedChapterNode {
    pub chapter_id: ID,
    pub work_id: ID,
    pub work_title: String,
    pub display_number: String,
    pub times: i64,
    pub coins: i64,
}

impl From<OpenedChapter> for OpenedChapterNode {
    fn from(c: OpenedChapter) -> Self {
        Self {
            chapter_id: id_of(c.chapter_id),
            work_id: id_of(c.work_id),
            work_title: c.work_title,
            display_number: domain::content::display_number(c.number),
            times: c.times,
            coins: c.coins,
        }
    }
}

/// Who sells. Each part can be empty.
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
    /// Subscriptions or coins are being sold.
    pub open: bool,
    /// Payments are pretended: no money moves.
    pub test: bool,
    pub plans: Vec<PlanNode>,
    pub packages: Vec<CoinPackageNode>,
    pub seller: Option<Seller>,
    pub terms_version: String,
    /// Days to give up and get everything back.
    pub regret_days: i64,
}

impl From<Offer> for OfferNode {
    fn from(o: Offer) -> Self {
        Self {
            open: o.open,
            test: o.test,
            plans: o.plans.into_iter().map(Into::into).collect(),
            packages: o.packages.into_iter().map(Into::into).collect(),
            seller: o.seller.map(Into::into),
            terms_version: o.terms_version,
            regret_days: REGRET_DAYS,
        }
    }
}

/// A purchase, with what was sold at the time.
#[derive(SimpleObject)]
#[graphql(name = "Order")]
pub struct OrderNode {
    pub id: ID,
    /// Of the plan or the package.
    pub plan_name: String,
    /// Zero for coins.
    pub days: i32,
    /// Zero for a plan.
    pub coins: i32,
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
    /// The buyer can still give up and get everything back. For coins, only
    /// while all of them are there.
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
            coins: o.coins,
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

/// What the panel turned on.
#[derive(SimpleObject)]
pub struct SiteParts {
    /// Subscriptions, coins and paid chapters.
    pub sales: bool,
    pub donations: bool,
    /// The server has who takes the payments, for each one.
    pub can_charge: bool,
    pub can_donate: bool,
    /// Donations are pretended: no money moves.
    pub donations_test: bool,
    /// Readers can ask for a group that translates.
    pub group_requests: bool,
    /// There are groups that translate to show.
    pub groups: bool,
}

impl From<application::donations::SiteParts> for SiteParts {
    fn from(p: application::donations::SiteParts) -> Self {
        Self {
            sales: p.sales,
            donations: p.donations,
            can_charge: p.can_charge,
            can_donate: p.can_donate,
            donations_test: p.donations_test,
            group_requests: p.group_requests,
            groups: p.groups,
        }
    }
}

/// A gift waiting for the payment.
#[derive(SimpleObject)]
#[graphql(name = "Donation")]
pub struct DonationNode {
    /// To ask whether it arrived.
    pub reference: String,
    /// The page to pay, to open inside the site.
    pub url: String,
}

impl From<application::donations::Donation> for DonationNode {
    fn from(d: application::donations::Donation) -> Self {
        Self {
            reference: d.reference,
            url: d.url,
        }
    }
}

#[derive(SimpleObject)]
#[graphql(name = "BillingSettings")]
pub struct BillingSettingsNode {
    pub sales_enabled: bool,
    pub donations_enabled: bool,
    pub seller: Seller,
}

impl From<BillingSettings> for BillingSettingsNode {
    fn from(s: BillingSettings) -> Self {
        Self {
            sales_enabled: s.sales_enabled,
            donations_enabled: s.donations_enabled,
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
    /// Coins in the wallets now, still to be used.
    pub coins: i64,
    /// Coins used in the last 30 days.
    pub coins_used: i64,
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
            coins: t.coins,
            coins_used: t.coins_used,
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
