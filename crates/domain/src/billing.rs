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
/// Version of the page of terms the buyer accepts; change it with the text.
pub const TERMS_VERSION: &str = "2026-12-22";

/// Who sells. Buyers must be able to see it (Decreto 7.962/2013, art. 2).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct BillingSettings {
    pub sales_enabled: bool,
    pub seller_name: String,
    /// CPF or CNPJ.
    pub seller_document: String,
    pub seller_address: String,
    pub seller_email: String,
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

/// A purchase, with what was sold at the time.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct Order {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub plan_id: Uuid,
    pub plan_name: String,
    pub days: i32,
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
}

impl Order {
    /// The buyer can still give up and get the money back.
    pub fn can_regret(&self, now: Timestamp) -> bool {
        self.status == OrderStatus::Paid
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
