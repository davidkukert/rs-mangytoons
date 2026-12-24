//! Purchases paid in a coin of the Solana network. The API reads the account
//! of the shop: whatever arrives is kept, pays the order whose code it brings,
//! or waits for the team.

use chrono::{Duration, Utc};
use domain::{
    billing::{Order, OrderStatus},
    crypto::{
        is_enough, is_over, price_in_coin, CryptoCoin, CryptoQuote, TransferProblem, DUST,
        LATE_MINUTES, MAX_EXTRA, QUOTE_MINUTES,
    },
};
use infrastructure::{
    chain::{new_reference, Chain, Incoming},
    repos,
};
use rand::Rng;
use uuid::Uuid;

use crate::{billing::provider_error, rate_limit::policy, Actor, App, AppError, AppResult};

/// The last minutes are read again: servers are not all at the same point.
const READ_AGAIN_MINUTES: i64 = 10;

/// What the page to pay shows.
pub struct Quote {
    pub quote: CryptoQuote,
    /// Arrived in time, still not enough.
    pub received: i64,
    pub mint: String,
}

impl Quote {
    /// What a wallet opens, with everything filled in (Solana Pay).
    pub fn pay_url(&self) -> String {
        let left = (self.quote.amount - self.received).max(1);
        format!(
            "solana:{}?amount={}&spl-token={}&reference={}&label=Mangytoons",
            self.quote.wallet,
            domain::crypto::coin_text(left),
            self.mint,
            self.quote.reference
        )
    }
}

impl App {
    fn chain(&self) -> AppResult<&dyn Chain> {
        self.payments.chain().ok_or(AppError::NotFound("coin"))
    }

    /// Coins an order can be paid with; none when that isn't how the shop
    /// sells.
    pub async fn payment_coins(&self, actor: &Actor) -> AppResult<Vec<CryptoCoin>> {
        actor.require_user()?;
        match self.payments.chain() {
            Some(c) => c.coins().await.map_err(provider_error),
            None => Ok(Vec::new()),
        }
    }

    /// The price of an open order of the actor in a coin, good for some
    /// minutes. Asking again gives the same one while it is.
    pub async fn quote_order(
        &self,
        actor: &Actor,
        order: Uuid,
        coin: CryptoCoin,
    ) -> AppResult<Quote> {
        let user = actor.require_user()?;
        let chain = self.chain()?;
        self.rate_limiter
            .hit(&format!("quote:{user}"), policy::QUOTES_PER_USER)?;
        let order = repos::billing::order(&self.db, order)
            .await?
            .filter(|o| o.user_id == Some(user))
            .ok_or(AppError::NotFound("order"))?;
        if order.status != OrderStatus::Open || order.expires_at <= Utc::now() {
            return Err(AppError::Conflict("the order can't be paid".into()));
        }
        let wallet = chain.wallet();
        let mint = chain.mint(coin).to_string();
        if let Some(quote) = repos::crypto::good_quote(&self.db, order.id, coin, wallet).await? {
            let received = repos::crypto::received(&self.db, quote.id).await?;
            return Ok(Quote {
                quote,
                received,
                mint,
            });
        }
        if !chain.coins().await.map_err(provider_error)?.contains(&coin) {
            return Err(AppError::NotFound("coin"));
        }
        // nothing sent from here on may be missed
        self.start_reading(chain, coin).await?;
        let rate = chain.rate(coin).await.map_err(provider_error)?;
        let price = price_in_coin(order.price_cents, rate);
        for _ in 0..20 {
            let quote = CryptoQuote {
                id: domain::new_id(),
                order_id: order.id,
                coin,
                reference: new_reference(),
                amount: price + rand::thread_rng().gen_range(0..=MAX_EXTRA),
                rate,
                wallet: wallet.into(),
                created_at: Utc::now(),
                expires_at: Utc::now() + Duration::minutes(QUOTE_MINUTES),
            };
            let mut tx = self.db.begin().await?;
            if let Some(quote) = repos::crypto::add_quote(&mut tx, &quote).await? {
                tx.commit().await?;
                return Ok(Quote {
                    quote,
                    received: 0,
                    mint,
                });
            }
        }
        Err(AppError::Conflict("too many open purchases".into()))
    }

    async fn start_reading(&self, chain: &dyn Chain, coin: CryptoCoin) -> AppResult<()> {
        let account = chain.account(coin);
        if repos::crypto::scan(&self.db, coin, &account)
            .await?
            .is_none()
        {
            let last = chain.latest(coin).await.map_err(provider_error)?;
            repos::crypto::start_scan(&self.db, coin, &account, last.as_deref()).await?;
        }
        Ok(())
    }

    /// Reads what arrived at the wallet since the last time. Safe on several
    /// instances; repeating changes nothing. `false`: something is still to
    /// be read.
    pub async fn read_payments(&self) -> AppResult<bool> {
        let Some(chain) = self.payments.chain() else {
            return Ok(true);
        };
        let mut all = true;
        for coin in chain.coins().await.map_err(provider_error)? {
            self.start_reading(chain, coin).await?;
            all &= self.read_coin(chain, coin).await?;
        }
        Ok(all)
    }

    async fn read_coin(&self, chain: &dyn Chain, coin: CryptoCoin) -> AppResult<bool> {
        let account = chain.account(coin);
        let Some(scan) = repos::crypto::scan(&self.db, coin, &account).await? else {
            return Ok(false);
        };
        let list = chain
            .incoming(coin, scan.cursor.as_deref())
            .await
            .map_err(provider_error)?;
        let signatures: Vec<String> = list.iter().map(|t| t.signature.clone()).collect();
        let new = repos::crypto::unknown(&self.db, coin, &signatures).await?;
        // before the shop started to look: not a purchase
        let since = scan.started_at - Duration::minutes(LATE_MINUTES);
        let settled = Utc::now() - Duration::minutes(READ_AGAIN_MINUTES);
        let (mut all, mut cursor) = (true, None);
        for t in &list {
            match t.amount {
                None => all = false,
                Some(amount) if amount >= DUST && t.at >= since && new.contains(&t.signature) => {
                    self.take_transfer(coin, t).await?;
                }
                Some(_) => {}
            }
            if all && t.at < settled {
                cursor = Some(t.signature.as_str());
            }
        }
        if let Some(c) = cursor.filter(|c| Some(*c) != scan.cursor.as_deref()) {
            repos::crypto::move_scan(&self.db, coin, &account, c).await?;
        }
        Ok(all)
    }

    /// Keeps something that arrived and delivers what it paid.
    async fn take_transfer(&self, coin: CryptoCoin, t: &Incoming) -> AppResult<()> {
        let mut tx = self.db.begin().await?;
        let quote = repos::crypto::quote_of(&mut *tx, coin, t).await?;
        // payments of the same order wait for each other
        let order = match &quote {
            Some(q) => repos::billing::lock_order(&mut tx, q.order_id).await?,
            None => None,
        };
        let id = quote.as_ref().map(|q| q.id);
        let (Some(quote), Some(order)) = (quote, order) else {
            repos::crypto::add_transfer(&mut *tx, coin, t, id, Some(TransferProblem::NoOrder))
                .await?;
            tx.commit().await?;
            return Ok(());
        };
        let sum = repos::crypto::received(&mut *tx, quote.id).await? + t.amount.unwrap_or(0);
        let user = match order.user_id {
            Some(u) if repos::billing::lock_user(&mut tx, u).await? => Some(u),
            _ => None,
        };
        let waits = |o: &Order| match o.status {
            OrderStatus::Open | OrderStatus::Expired => None,
            _ => Some(TransferProblem::AlreadyPaid),
        };
        let problem = waits(&order)
            .or((quote.coin != coin).then_some(TransferProblem::OtherCoin))
            .or((t.at > quote.expires_at + Duration::minutes(LATE_MINUTES))
                .then_some(TransferProblem::Late))
            .or(user.is_none().then_some(TransferProblem::NoAccount))
            .or((!is_enough(sum, quote.amount)).then_some(TransferProblem::Short));
        let over = is_over(sum, quote.amount).then_some(TransferProblem::Over);
        if !repos::crypto::add_transfer(&mut *tx, coin, t, id, problem.or(over)).await? {
            return Ok(());
        }
        let (None, Some(user)) = (problem, user) else {
            tracing::warn!(order = %order.id, ?problem, "payment waits for the team");
            tx.commit().await?;
            return Ok(());
        };
        repos::crypto::count_parts(&mut *tx, quote.id).await?;
        let paid = repos::billing::mark_paid(&mut *tx, order.id, &t.signature).await?;
        self.give_order(&mut tx, &order, user).await?;
        tx.commit().await?;
        self.receipt(&paid, false).await;
        Ok(())
    }
}
