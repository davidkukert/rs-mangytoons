//! The Solana network, read through public servers. No key passes here: the
//! wallet of the shop is only an address.

use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use chrono::DateTime;
use curve25519_dalek::edwards::CompressedEdwardsY;
use domain::crypto::CryptoCoin;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::chain::{Chain, Incoming, Pretended};

const TOKENS: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const TOKEN_ACCOUNTS: &str = "ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL";
const USDC: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
const USDT: &str = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";
/// USDC of the network of tests, worth nothing. There is no USDT there.
const TEST_USDC: &str = "4zMMC9srt5Ri5X14GAgXhaHii3GnPAEERYPJgZJDncDU";
const PRICES: &str =
    "https://api.coingecko.com/api/v3/simple/price?ids=usd-coin,tether&vs_currencies=brl";

/// Payments read at a time; the rest is for the next time.
const BATCH: usize = 100;
const PAGE: usize = 1000;
const MAX_PAGES: usize = 10;
/// Many people waiting ask the network once. The public servers take some 10
/// questions of a kind in 10 seconds.
const LIST_FOR: Duration = Duration::from_secs(5);
const RATE_FOR: Duration = Duration::from_secs(60);
/// Without an answer, the last price is still good for this long.
const OLD_RATE_FOR: Duration = Duration::from_secs(600);
const NOT_READY_FOR: Duration = Duration::from_secs(60);
/// Before asking again a server that had too many questions.
const BREATH: Duration = Duration::from_secs(2);
const REMEMBERED: usize = 5000;

pub type Address = [u8; 32];

pub fn address(text: &str) -> Option<Address> {
    let mut out = [0u8; 32];
    match bs58::decode(text).onto(&mut out) {
        Ok(32) => Some(out),
        _ => None,
    }
}

/// The account where a wallet keeps a coin.
fn token_account(wallet: &Address, mint: &Address) -> Option<String> {
    let (tokens, accounts) = (address(TOKENS)?, address(TOKEN_ACCOUNTS)?);
    (0..=255u8).rev().find_map(|bump| {
        let hash: Address = Sha256::new()
            .chain_update(wallet)
            .chain_update(tokens)
            .chain_update(mint)
            .chain_update([bump])
            .chain_update(accounts)
            .chain_update(b"ProgramDerivedAddress")
            .finalize()
            .into();
        // these addresses never have a key: they are not points of the curve
        let has_key = CompressedEdwardsY(hash).decompress().is_some();
        (!has_key).then(|| bs58::encode(hash).into_string())
    })
}

type Kept<K, V> = Mutex<HashMap<K, (Instant, V)>>;

fn kept<K: std::hash::Hash + Eq, V: Clone>(m: &Kept<K, V>, k: &K, time: Duration) -> Option<V> {
    let m = m.lock().ok()?;
    m.get(k)
        .filter(|(at, _)| at.elapsed() < time)
        .map(|(_, v)| v.clone())
}

fn keep<K: std::hash::Hash + Eq, V>(m: &Kept<K, V>, k: K, v: V) {
    if let Ok(mut m) = m.lock() {
        if m.len() >= REMEMBERED {
            m.clear();
        }
        m.insert(k, (Instant::now(), v));
    }
}

pub struct Solana {
    http: reqwest::Client,
    servers: Vec<String>,
    wallet: String,
    /// Coin, mint and account of the shop.
    coins: Vec<(CryptoCoin, &'static str, String)>,
    ready: Kept<CryptoCoin, bool>,
    rates: Kept<CryptoCoin, i64>,
    lists: Kept<(CryptoCoin, Option<String>), Vec<Signature>>,
    /// Final payments never change.
    read: Kept<(CryptoCoin, String), Incoming>,
}

#[derive(Deserialize)]
struct Answer {
    result: Option<Value>,
    error: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Signature {
    signature: String,
    err: Option<Value>,
    block_time: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Transaction {
    meta: Meta,
    transaction: Body,
}

#[derive(Deserialize)]
struct Body {
    message: Message,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    account_keys: Vec<Key>,
}

#[derive(Deserialize)]
struct Key {
    pubkey: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Meta {
    err: Option<Value>,
    #[serde(default)]
    pre_token_balances: Option<Vec<Held>>,
    #[serde(default)]
    post_token_balances: Option<Vec<Held>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Held {
    account_index: usize,
    mint: String,
    owner: Option<String>,
    ui_token_amount: Amount,
}

#[derive(Deserialize)]
struct Amount {
    amount: String,
}

impl Transaction {
    /// How much of a coin arrived at an account (0: nothing), who sent it and
    /// every address. What counts is the balance: it can't lie about the coin.
    fn arrived(self, account: &str, mint: &str) -> (i64, String, Vec<String>) {
        let keys: Vec<String> = self
            .transaction
            .message
            .account_keys
            .into_iter()
            .map(|k| k.pubkey)
            .collect();
        if self.meta.err.is_some() {
            return (0, String::new(), keys);
        }
        let mut change: HashMap<usize, (i128, Option<String>)> = HashMap::new();
        for (sign, held) in [
            (-1, self.meta.pre_token_balances),
            (1, self.meta.post_token_balances),
        ] {
            for h in held.into_iter().flatten().filter(|h| h.mint == mint) {
                let e = change.entry(h.account_index).or_default();
                e.0 += sign * h.ui_token_amount.amount.parse::<i128>().unwrap_or(0);
                e.1 = h.owner.or(e.1.take());
            }
        }
        let ours = keys.iter().position(|k| k == account);
        let got = ours.and_then(|i| change.get(&i)).map_or(0, |c| c.0);
        let sender = change
            .into_values()
            .filter(|c| c.0 < 0)
            .min_by_key(|c| c.0)
            .and_then(|c| c.1)
            .unwrap_or_default();
        (i64::try_from(got.max(0)).unwrap_or(i64::MAX), sender, keys)
    }
}

impl Solana {
    /// `test`: the network of tests, where nothing is worth money.
    pub fn new(wallet: &str, servers: Vec<String>, test: bool) -> Result<Self, String> {
        let owner = address(wallet).ok_or("not the address of a wallet")?;
        let mints: &[_] = match test {
            true => &[(CryptoCoin::Usdc, TEST_USDC)],
            false => &[(CryptoCoin::Usdc, USDC), (CryptoCoin::Usdt, USDT)],
        };
        let coins = mints
            .iter()
            .map(|(coin, mint)| {
                let account = address(mint).and_then(|m| token_account(&owner, &m));
                Ok((*coin, *mint, account.ok_or("no account for the coin")?))
            })
            .collect::<Result<_, String>>()?;
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(12))
            .redirect(reqwest::redirect::Policy::none())
            // some servers refuse who doesn't say what it is
            .user_agent("shop-payments")
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            http,
            servers,
            wallet: wallet.into(),
            coins,
            ready: Kept::default(),
            rates: Kept::default(),
            lists: Kept::default(),
            read: Kept::default(),
        })
    }

    fn coin(&self, coin: CryptoCoin) -> Result<(&'static str, &str), String> {
        self.coins
            .iter()
            .find(|c| c.0 == coin)
            .map(|c| (c.1, c.2.as_str()))
            .ok_or_else(|| format!("{coin} is not in this network"))
    }

    async fn ask(&self, server: &str, body: &str) -> Result<Value, String> {
        // an address may have a key in it: errors go without it
        let send = || {
            self.http
                .post(server)
                .header("content-type", "application/json")
                .body(body.to_owned())
                .send()
        };
        let mut res = send().await.map_err(|e| e.without_url().to_string())?;
        if res.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            tokio::time::sleep(BREATH).await;
            res = send().await.map_err(|e| e.without_url().to_string())?;
        }
        let status = res.status();
        let bytes = res.bytes().await.map_err(|e| e.without_url().to_string())?;
        if !status.is_success() {
            return Err(status.to_string());
        }
        let a: Answer = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        match a.error {
            Some(e) => Err(e.to_string().chars().take(200).collect()),
            None => Ok(a.result.unwrap_or(Value::Null)),
        }
    }

    /// The first server with a good answer. `null` may only mean that one is
    /// behind the others.
    async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let body =
            json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
        let mut last = Ok(Value::Null);
        for (i, server) in self.servers.iter().enumerate() {
            match self.ask(server, &body).await {
                Ok(Value::Null) => last = Ok(Value::Null),
                Ok(v) => return Ok(v),
                Err(e) => {
                    tracing::warn!(server = i + 1, method, error = %e, "solana");
                    if last.is_ok() {
                        last = Err(format!("solana: {e}"));
                    }
                }
            }
        }
        last
    }

    async fn signatures(
        &self,
        account: &str,
        after: Option<&str>,
    ) -> Result<Vec<Signature>, String> {
        let mut all: Vec<Signature> = Vec::new();
        for _ in 0..MAX_PAGES {
            let mut o = json!({ "limit": PAGE, "commitment": "finalized" });
            if let Some(s) = after {
                o["until"] = json!(s);
            }
            if let Some(s) = all.last() {
                o["before"] = json!(s.signature);
            }
            let v = self
                .call("getSignaturesForAddress", json!([account, o]))
                .await?;
            let page: Vec<Signature> =
                serde_json::from_value(v).map_err(|e| format!("solana: {e}"))?;
            let more = page.len() == PAGE;
            all.extend(page);
            if !more {
                all.reverse();
                return Ok(all);
            }
        }
        // the oldest ones would be lost
        Err("solana: too much to read".into())
    }

    async fn read(&self, coin: CryptoCoin, s: &Signature) -> Result<Option<Incoming>, String> {
        let (mint, account) = self.coin(coin)?;
        let how = json!({ "encoding": "jsonParsed", "commitment": "finalized",
            "maxSupportedTransactionVersion": 1 });
        let v = self
            .call("getTransaction", json!([s.signature, how]))
            .await?;
        let (Some(at), false) = (
            s.block_time.and_then(|t| DateTime::from_timestamp(t, 0)),
            v.is_null(),
        ) else {
            return Ok(None);
        };
        let t: Transaction = serde_json::from_value(v).map_err(|e| format!("solana: {e}"))?;
        let (amount, sender, keys) = t.arrived(account, mint);
        let t = Incoming {
            signature: s.signature.clone(),
            at,
            amount: Some(amount),
            sender,
            keys,
        };
        keep(&self.read, (coin, t.signature.clone()), t.clone());
        Ok(Some(t))
    }
}

impl Pretended for Solana {
    fn pretends(&self) -> bool {
        // money of tests moves nothing either
        self.coins.iter().any(|c| c.1 == TEST_USDC)
    }
}

#[async_trait::async_trait]
impl Chain for Solana {
    fn wallet(&self) -> &str {
        &self.wallet
    }
    fn account(&self, coin: CryptoCoin) -> String {
        self.coin(coin).map(|c| c.1.into()).unwrap_or_default()
    }
    fn mint(&self, coin: CryptoCoin) -> &str {
        self.coin(coin).map(|c| c.0).unwrap_or_default()
    }

    /// A wallet only has the account of a coin after receiving it once.
    async fn coins(&self) -> Result<Vec<CryptoCoin>, String> {
        let mut out = Vec::new();
        for (coin, _, account) in &self.coins {
            let ready = match kept(&self.ready, coin, Duration::MAX) {
                Some(true) => true,
                Some(false) if kept(&self.ready, coin, NOT_READY_FOR).is_some() => false,
                _ => {
                    let how = json!({ "encoding": "base64", "commitment": "finalized" });
                    let v = self.call("getAccountInfo", json!([account, how])).await?;
                    let ready = v["value"].is_object();
                    if !ready {
                        tracing::warn!(%coin, "the wallet of the shop never received this coin: not offered");
                    }
                    keep(&self.ready, *coin, ready);
                    ready
                }
            };
            if ready {
                out.push(*coin);
            }
        }
        Ok(out)
    }

    async fn rate(&self, coin: CryptoCoin) -> Result<i64, String> {
        if let Some(r) = kept(&self.rates, &coin, RATE_FOR) {
            return Ok(r);
        }
        let fresh = async {
            let res = self.http.get(PRICES).send().await?.error_for_status()?;
            res.bytes().await
        };
        let read = |v: &Value, name: &str| {
            let r = v[name]["brl"].as_f64()?;
            // anything else is a mistake of theirs
            (1.0..100.0)
                .contains(&r)
                .then_some((r * 1_000_000.0).round() as i64)
        };
        match fresh.await {
            Ok(b) => {
                let v: Value = serde_json::from_slice(&b).unwrap_or_default();
                for (c, name) in [(CryptoCoin::Usdc, "usd-coin"), (CryptoCoin::Usdt, "tether")] {
                    if let Some(r) = read(&v, name) {
                        keep(&self.rates, c, r);
                    }
                }
            }
            Err(e) => tracing::warn!(error = %e.without_url(), "prices of the coins"),
        }
        kept(&self.rates, &coin, OLD_RATE_FOR).ok_or_else(|| "no price for the coin".into())
    }

    async fn latest(&self, coin: CryptoCoin) -> Result<Option<String>, String> {
        let how = json!({ "limit": 1, "commitment": "finalized" });
        let v = self
            .call("getSignaturesForAddress", json!([self.coin(coin)?.1, how]))
            .await?;
        Ok(v[0]["signature"].as_str().map(String::from))
    }

    async fn incoming(
        &self,
        coin: CryptoCoin,
        after: Option<&str>,
    ) -> Result<Vec<Incoming>, String> {
        let key = (coin, after.map(String::from));
        let list = match kept(&self.lists, &key, LIST_FOR) {
            Some(l) => l,
            None => {
                let l = self.signatures(self.coin(coin)?.1, after).await?;
                keep(&self.lists, key, l.clone());
                l
            }
        };
        let mut out = Vec::new();
        let mut left = BATCH;
        for s in list.iter().filter(|s| s.err.is_none()) {
            let known = kept(&self.read, &(coin, s.signature.clone()), Duration::MAX);
            let t = match known {
                Some(t) => Ok(Some(t)),
                None if left == 0 => Ok(None),
                None => {
                    left -= 1;
                    self.read(coin, s).await
                }
            };
            out.push(match t {
                Ok(Some(t)) => t,
                missing => {
                    if let Err(e) = missing {
                        tracing::warn!(error = %e, "payment not read yet");
                    }
                    let at = s.block_time.and_then(|t| DateTime::from_timestamp(t, 0));
                    Incoming {
                        signature: s.signature.clone(),
                        at: at.unwrap_or_else(chrono::Utc::now),
                        amount: None,
                        sender: String::new(),
                        keys: Vec::new(),
                    }
                }
            });
            if left == 0 && out.last().is_some_and(|t| t.amount.is_none()) {
                break;
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn account_of_a_wallet() {
        // the wallet people burn coins with, as the network answers
        let wallet = address("1nc1nerator11111111111111111111111111111111").unwrap();
        let account = token_account(&wallet, &address(USDC).unwrap()).unwrap();
        assert_eq!(account, "HJBFa89kpAX47JnpEP3u1TpxxQkLomY5M8XttaYx7N1Y");
    }

    #[test]
    fn addresses() {
        assert!(address(USDC).is_some() && address(TEST_USDC).is_some());
        for bad in [
            "",
            "abc",
            "0OIl",
            "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1vv",
            "é",
        ] {
            assert!(address(bad).is_none(), "{bad}");
        }
    }

    fn transaction(mint: &str, before: &str, after: &str, err: Value) -> Transaction {
        let held = |i: usize, owner: &str, amount: &str| {
            json!({ "accountIndex": i, "mint": mint, "owner": owner,
            "uiTokenAmount": { "amount": amount, "decimals": 6 } })
        };
        serde_json::from_value(json!({
            "slot": 1, "blockTime": 2,
            "meta": { "err": err, "fee": 5000,
                "preTokenBalances": [held(1, "ana", "5000000"), held(2, "shop", before)],
                "postTokenBalances": [held(1, "ana", "3000000"), held(2, "shop", after)] },
            "transaction": { "message": { "accountKeys": [
                { "pubkey": "ana", "signer": true }, { "pubkey": "from" }, { "pubkey": "to" }, { "pubkey": "code" }] } },
        }))
        .unwrap()
    }

    #[test]
    fn what_arrived() {
        let read =
            |mint, before, after, err| transaction(mint, before, after, err).arrived("to", "usdc");
        let (amount, sender, keys) = read("usdc", "10", "2000010", Value::Null);
        assert_eq!((amount, sender.as_str()), (2_000_000, "ana"));
        assert!(keys.contains(&"code".into()));
        // another coin, money leaving, or a payment that failed
        assert_eq!(read("fake", "0", "2000000", Value::Null).0, 0);
        assert_eq!(read("usdc", "2000000", "0", Value::Null).0, 0);
        assert_eq!(read("usdc", "0", "2000000", json!("x")).0, 0);
    }

    /// Reads the real network, moving nothing. By hand:
    /// `cargo test -p infrastructure real_network -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "asks public servers"]
    async fn real_network() {
        let servers = [
            "https://solana-rpc.publicnode.com",
            "https://api.mainnet-beta.solana.com",
        ];
        for server in servers {
            let wallet = "1nc1nerator11111111111111111111111111111111";
            let net = Solana::new(wallet, vec![server.into()], false).unwrap();
            println!("{server}: {:?}", net.coins().await);
            println!(
                "  rates {:?} {:?}",
                net.rate(CryptoCoin::Usdc).await,
                net.rate(CryptoCoin::Usdt).await
            );
            let (_, account) = net.coin(CryptoCoin::Usdc).unwrap();
            let all = net.signatures(account, None).await.unwrap();
            for s in all.iter().rev().filter(|s| s.err.is_none()).take(3) {
                let t = net.read(CryptoCoin::Usdc, s).await.unwrap().unwrap();
                println!("  {} {:?} {} keys", t.at, t.amount, t.keys.len());
            }
            // the whole history was a lot to ask
            tokio::time::sleep(Duration::from_secs(11)).await;
            let last = net.latest(CryptoCoin::Usdc).await.unwrap().unwrap();
            assert!(net
                .incoming(CryptoCoin::Usdc, Some(&last))
                .await
                .unwrap()
                .is_empty());
        }
    }
}
