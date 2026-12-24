//! Purchases paid with coins worth a dollar, in the Solana network.

use uuid::Uuid;

use crate::Timestamp;

text_enum! {
    pub enum CryptoCoin {
        Usdc => "usdc",
        Usdt => "usdt",
    }
}

text_enum! {
    /// Why a payment waits for the team.
    pub enum TransferProblem {
        /// Nothing tells what it pays.
        NoOrder => "no_order",
        Short => "short",
        /// It paid the order and something is left.
        Over => "over",
        /// After the price expired.
        Late => "late",
        AlreadyPaid => "already_paid",
        OtherCoin => "other_coin",
        /// The buyer deleted the account.
        NoAccount => "no_account",
    }
}

/// How long a price in the coin is good for.
pub const QUOTE_MINUTES: i64 = 30;
/// Paid in the last minute and written a bit later.
pub const LATE_MINUTES: i64 = 5;
/// Less than this (millionths) is noise, not a payment.
pub const DUST: i64 = 10_000;
/// What is added to the price so that no two are equal, at most (millionths).
pub const MAX_EXTRA: i64 = 5_000;

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "sqlx", derive(sqlx::FromRow))]
pub struct CryptoQuote {
    pub id: Uuid,
    pub order_id: Uuid,
    pub coin: CryptoCoin,
    pub reference: String,
    pub amount: i64,
    pub rate: i64,
    pub wallet: String,
    pub created_at: Timestamp,
    pub expires_at: Timestamp,
}

/// Millionths of the coin for a price, rounded up. `rate`: millionths of real
/// for one coin.
pub fn price_in_coin(cents: i32, rate: i64) -> i64 {
    let (cents, rate) = (i128::from(cents), i128::from(rate.max(1)));
    i64::try_from((cents * 10_000_000_000 + rate - 1) / rate).unwrap_or(i64::MAX)
}

/// At most 1% is forgiven.
pub fn is_enough(received: i64, asked: i64) -> bool {
    i128::from(received) * 100 >= i128::from(asked) * 99
}

/// More than 1% over: something has to go back.
pub fn is_over(received: i64, asked: i64) -> bool {
    i128::from(received) * 100 > i128::from(asked) * 101
}

/// `1772996` as `1.772996`, the way wallets write it.
pub fn coin_text(millionths: i64) -> String {
    let text = format!("{}.{:06}", millionths / 1_000_000, millionths % 1_000_000);
    text.trim_end_matches('0').trim_end_matches('.').into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prices() {
        assert_eq!(price_in_coin(1000, 5_000_000), 2_000_000);
        assert_eq!(price_in_coin(1000, 5_640_171), 1_772_996);
        assert_eq!(
            price_in_coin(1_000_000, 1),
            i64::from(1_000_000) * 10_000_000_000
        );
        assert_eq!(coin_text(1_772_996), "1.772996");
        assert_eq!(coin_text(2_000_000), "2");
        assert_eq!(coin_text(10_500_000), "10.5");
        assert_eq!(coin_text(1), "0.000001");
    }

    #[test]
    fn a_percent_is_forgiven() {
        assert!(is_enough(990_000, 1_000_000) && !is_enough(989_999, 1_000_000));
        assert!(is_over(1_010_001, 1_000_000) && !is_over(1_010_000, 1_000_000));
    }
}
