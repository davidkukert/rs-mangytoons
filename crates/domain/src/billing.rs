use serde::Serialize;
use uuid::Uuid;

use crate::Timestamp;

text_enum! {
    /// What happened to a purchase.
    pub enum OrderStatus {
        /// Waiting for the payment.
        Open => "open",
        Paid => "paid",
        Expired => "expired",
        /// The access is over; the money is on its way back.
        Refunding => "refunding",
        Refunded => "refunded",
    }
}

/// Who changes their mind within this time gets the money back (Código de
/// Defesa do Consumidor, art. 49).
pub const REGRET_DAYS: i64 = 7;
/// Version of the original terms (`application/src/pages/terms.md`); change it
/// with the text. Terms written in the panel use the moment they were saved.
pub const TERMS_VERSION: &str = "2026-12-24.3";

/// The parts of the site about money, each turned on in the panel, and who
/// sells. The seller is optional: readers see what is filled in. Decreto
/// 7.962/2013, art. 2, asks stores to show it; that choice is of who runs the
/// site.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct BillingSettings {
    /// Subscriptions and coins. Off: they are nowhere, and everyone reads
    /// every published chapter.
    pub sales_enabled: bool,
    /// Gifts to the site, for nothing in return.
    pub donations_enabled: bool,
    pub seller_name: String,
    /// CPF or CNPJ.
    pub seller_document: String,
    pub seller_address: String,
    pub seller_email: String,
}

impl BillingSettings {
    pub fn has_seller(&self) -> bool {
        self.seller_lines().next().is_some()
    }

    /// What is filled in, in the order it is shown.
    pub fn seller_lines(&self) -> impl Iterator<Item = &str> {
        [
            &self.seller_name,
            &self.seller_document,
            &self.seller_address,
            &self.seller_email,
        ]
        .into_iter()
        .map(String::as_str)
        .filter(|v| !v.is_empty())
    }
}

/// A period of access for a price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Plan {
    pub id: Uuid,
    pub name: String,
    pub days: i32,
    pub price_cents: i32,
    pub is_active: bool,
    pub created_at: Timestamp,
}

/// Coins for a price.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct CoinPackage {
    pub id: Uuid,
    pub name: String,
    pub coins: i32,
    pub price_cents: i32,
    pub is_active: bool,
    pub created_at: Timestamp,
}

text_enum! {
    /// Why the coins of someone changed.
    pub enum CoinEntryKind {
        Purchase => "purchase",
        /// The money of a purchase went back.
        Refund => "refund",
        /// A chapter was opened.
        Unlock => "unlock",
        /// The chapter was removed while it was still paid.
        UnlockReturned => "unlock_returned",
        /// Given by the team.
        Courtesy => "courtesy",
        /// Taken by the team.
        Correction => "correction",
    }
}

/// Coins of someone. Below zero when money went back after they were used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Balance {
    pub bought: i64,
    pub given: i64,
}

impl Balance {
    pub fn total(&self) -> i64 {
        self.bought + self.given
    }

    /// What `price` takes from the bought and from the given coins, the given
    /// ones first. `None`: not enough.
    pub fn split(&self, price: i32) -> Option<(i32, i32)> {
        let price64 = i64::from(price);
        if price < 0 || self.total() < price64 {
            return None;
        }
        let given = self.given.clamp(0, price64) as i32;
        Some((price - given, given))
    }
}

/// How the new chapters of a work are sold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct PaidChapters {
    /// Free for everyone after these days; `None`: when someone frees them.
    pub days: Option<i32>,
    /// Price of each one; `None`: only for subscribers.
    pub coins: Option<i32>,
}

/// A purchase, with what was sold at the time.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Order {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    /// One of the two: a plan or a package of coins.
    pub plan_id: Option<Uuid>,
    pub package_id: Option<Uuid>,
    /// Of the plan or the package.
    pub plan_name: String,
    pub days: i32,
    pub coins: i32,
    pub price_cents: i32,
    pub status: OrderStatus,
    pub is_renewal: bool,
    pub checkout_url: Option<String>,
    pub payment_ref: Option<String>,
    pub expires_at: Timestamp,
    pub checks: i32,
    pub created_at: Timestamp,
    pub paid_at: Option<Timestamp>,
    pub refund_reason: Option<String>,
    pub refunded_at: Option<Timestamp>,
    /// Its coins are still in the wallet (always, for a plan).
    pub unspent: bool,
}

impl Order {
    /// The buyer can still give up and get the money back.
    pub fn can_regret(&self, now: Timestamp) -> bool {
        self.status == OrderStatus::Paid
            && self.unspent
            && self
                .paid_at
                .is_some_and(|p| now < p + chrono::Duration::days(REGRET_DAYS))
    }
}

/// Whether the text has the digits of a CPF or CNPJ, check digits included.
pub fn is_valid_document(text: &str) -> bool {
    let d: Vec<u32> = text.chars().filter_map(|c| c.to_digit(10)).collect();
    if text
        .chars()
        .any(|c| !c.is_ascii_digit() && !".-/ ".contains(c))
        || d.windows(2).all(|w| w[0] == w[1])
    {
        return false;
    }
    let check = |n: usize, top: u32| {
        // weights go down to 2; in a CNPJ they restart at 9
        let sum: u32 = (0..n)
            .map(|i| {
                let w = (n - i) as u32 + 1;
                d[i] * if w > top { w - top + 1 } else { w }
            })
            .sum();
        let r = sum % 11;
        d[n] == if r < 2 { 0 } else { 11 - r }
    };
    match d.len() {
        11 => check(9, 11) && check(10, 11),
        14 => check(12, 9) && check(13, 9),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_coins_go_first() {
        let b = |bought, given| Balance { bought, given };
        assert_eq!(b(10, 3).split(5), Some((2, 3)));
        assert_eq!(b(10, 8).split(5), Some((0, 5)));
        assert_eq!(b(5, 0).split(5), Some((5, 0)));
        assert_eq!(b(4, 0).split(5), None);
        // a debt is covered before anything else
        assert_eq!(b(-10, 12).split(5), None);
        assert_eq!(b(-10, 15).split(5), Some((0, 5)));
        assert_eq!(b(9, -3).split(6), Some((6, 0)));
        assert_eq!(b(9, 0).split(-1), None);
    }

    #[test]
    fn documents() {
        assert!(is_valid_document("529.982.247-25"));
        assert!(is_valid_document("11.222.333/0001-81"));
        for bad in [
            "529.982.247-26",
            "11.222.333/0001-82",
            "111.111.111-11",
            "123",
            "",
            "x",
        ] {
            assert!(!is_valid_document(bad), "{bad}");
        }
    }
}
