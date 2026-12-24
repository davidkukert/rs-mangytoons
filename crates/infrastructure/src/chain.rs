//! Payments read from a public network: the money goes straight to the wallet
//! of the shop, and nobody but its owner can move it from there.

use std::sync::Mutex;

use domain::{crypto::CryptoCoin, Timestamp};
use rand::RngCore;
use uuid::Uuid;

use crate::payments::{Checkout, Payment, Payments};

/// Something that arrived at an account of the shop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incoming {
    pub signature: String,
    pub at: Timestamp,
    /// Millionths of the coin; 0: nothing of it arrived. `None`: the network
    /// has it, but it couldn't be read now.
    pub amount: Option<i64>,
    pub sender: String,
    /// Every address in it, the code of the order among them.
    pub keys: Vec<String>,
}

#[async_trait::async_trait]
pub trait Chain: Send + Sync {
    /// The wallet of the shop, and its account of a coin.
    fn wallet(&self) -> &str;
    fn account(&self, coin: CryptoCoin) -> String;
    fn mint(&self, coin: CryptoCoin) -> &str;
    /// Coins the shop can receive now.
    async fn coins(&self) -> Result<Vec<CryptoCoin>, String>;
    /// Millionths of real for one coin.
    async fn rate(&self, coin: CryptoCoin) -> Result<i64, String>;
    /// The last thing that happened to the account.
    async fn latest(&self, coin: CryptoCoin) -> Result<Option<String>, String>;
    /// What came after a signature and can't be undone, oldest first.
    async fn incoming(
        &self,
        coin: CryptoCoin,
        after: Option<&str>,
    ) -> Result<Vec<Incoming>, String>;
}

/// The code of an order in the network: an address nobody has the key of.
pub fn new_reference() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    bs58::encode(bytes).into_string()
}

/// Payments of the network, on a page of the reader.
pub struct ChainPayments<C> {
    pub chain: C,
    reader_url: String,
}

impl<C: Chain> ChainPayments<C> {
    pub fn new(chain: C, reader_url: &str) -> Self {
        Self {
            chain,
            reader_url: reader_url.trim_end_matches('/').into(),
        }
    }
}

#[async_trait::async_trait]
impl<C: Chain + Pretended> Payments for ChainPayments<C> {
    fn pretends(&self) -> bool {
        self.chain.pretends()
    }
    fn chain(&self) -> Option<&dyn Chain> {
        Some(&self.chain)
    }
    async fn checkout(&self, c: &Checkout) -> Result<String, String> {
        Ok(format!("{}/pagar?pedido={}", self.reader_url, c.order_id))
    }
    // the account of the shop is read instead: see `App::read_payments`
    async fn find(&self, _: &str) -> Result<Option<Payment>, String> {
        Ok(None)
    }
    async fn of_order(&self, _: Uuid) -> Result<Vec<Payment>, String> {
        Ok(Vec::new())
    }
    async fn refund(&self, _: &str) -> Result<(), String> {
        Err("only the owner of the wallet can send money back".into())
    }
    fn is_authentic(&self, _: &str, _: &str, _: &str) -> bool {
        false
    }
}

pub trait Pretended {
    fn pretends(&self) -> bool {
        false
    }
}

/// A network that only exists in memory, for tests and development.
#[derive(Default)]
pub struct PretendChain {
    sent: Mutex<Vec<(CryptoCoin, Incoming)>>,
    down: Mutex<bool>,
}

/// Five reais for one coin.
pub const PRETEND_RATE: i64 = 5_000_000;

impl Pretended for PretendChain {
    fn pretends(&self) -> bool {
        true
    }
}

impl PretendChain {
    /// Returns the signature. `code`: of the order, when the wallet read it.
    pub fn send(&self, coin: CryptoCoin, amount: i64, code: Option<&str>, at: Timestamp) -> String {
        let signature = format!("pretend{}", Uuid::now_v7().simple());
        let t = Incoming {
            signature: signature.clone(),
            at,
            amount: Some(amount),
            sender: "PretendBuyer".into(),
            keys: code.map(String::from).into_iter().collect(),
        };
        self.add(coin, t);
        signature
    }
    pub fn add(&self, coin: CryptoCoin, t: Incoming) {
        if let Ok(mut all) = self.sent.lock() {
            all.push((coin, t));
        }
    }
    /// One that couldn't be read can be from now on.
    pub fn show(&self, signature: &str, amount: i64) {
        if let Ok(mut all) = self.sent.lock() {
            all.iter_mut()
                .filter(|(_, t)| t.signature == signature)
                .for_each(|(_, t)| t.amount = Some(amount));
        }
    }
    pub fn fail(&self, on: bool) {
        if let Ok(mut d) = self.down.lock() {
            *d = on;
        }
    }
    fn up(&self) -> Result<(), String> {
        match self.down.lock() {
            Ok(d) if !*d => Ok(()),
            _ => Err("the network is down".into()),
        }
    }
    fn of(&self, coin: CryptoCoin) -> Result<Vec<Incoming>, String> {
        self.up()?;
        let all = self.sent.lock().map_err(|e| e.to_string())?;
        Ok(all
            .iter()
            .filter(|(c, _)| *c == coin)
            .map(|(_, t)| t.clone())
            .collect())
    }
}

#[async_trait::async_trait]
impl Chain for PretendChain {
    fn wallet(&self) -> &str {
        "PretendShop"
    }
    fn account(&self, coin: CryptoCoin) -> String {
        format!("PretendShop-{coin}")
    }
    fn mint(&self, coin: CryptoCoin) -> &str {
        coin.as_str()
    }
    async fn coins(&self) -> Result<Vec<CryptoCoin>, String> {
        self.up()?;
        Ok(CryptoCoin::ALL.to_vec())
    }
    async fn rate(&self, _: CryptoCoin) -> Result<i64, String> {
        self.up()?;
        Ok(PRETEND_RATE)
    }
    async fn latest(&self, coin: CryptoCoin) -> Result<Option<String>, String> {
        Ok(self.of(coin)?.pop().map(|t| t.signature))
    }
    async fn incoming(
        &self,
        coin: CryptoCoin,
        after: Option<&str>,
    ) -> Result<Vec<Incoming>, String> {
        let all = self.of(coin)?;
        let from = after
            .and_then(|s| all.iter().position(|t| t.signature == s))
            .map_or(0, |i| i + 1);
        Ok(all[from..].to_vec())
    }
}
