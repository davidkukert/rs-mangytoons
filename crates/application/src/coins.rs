//! Coins: what each person has, and the chapters they open with them.

use std::collections::{HashMap, HashSet};

use domain::{
    billing::{Balance, CoinEntryKind, CoinPackage, Order},
    content::Chapter,
    validation::validate_len,
    Permission,
};
pub use infrastructure::repos::coins::{CoinEntry, OpenedChapter};
use infrastructure::repos::{self, coins::NewEntry};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

pub struct Wallet {
    pub balance: Balance,
    pub orders: Vec<Order>,
}

pub struct PackageInput {
    pub id: Option<Uuid>,
    pub name: String,
    pub coins: i32,
    pub price_cents: i32,
    pub is_active: bool,
}

impl App {
    // ----- paid chapters ------------------------------------------------------

    /// Whether the chapter is still paid and the actor can't read it.
    pub async fn chapter_locked(&self, actor: &Actor, chapter: &Chapter) -> AppResult<bool> {
        if !chapter.is_paid() || actor.has(Permission::ChaptersManage) {
            return Ok(false);
        }
        if self.group_reach(actor, chapter.id).await?.is_some() {
            return Ok(false);
        }
        let Some(user) = actor.user_id else {
            return Ok(true);
        };
        Ok(self.paid_and_open(user, &[chapter.id]).await?.is_empty())
    }

    /// The ones of these paid chapters the user reads: all for a subscriber,
    /// otherwise the ones they opened.
    pub async fn paid_and_open(&self, user: Uuid, chapters: &[Uuid]) -> AppResult<HashSet<Uuid>> {
        let (access, opened) = tokio::try_join!(
            repos::billing::access_until(&self.db, user),
            repos::coins::unlocked(&self.db, user, chapters),
        )?;
        Ok(match access {
            Some(_) => chapters.iter().copied().collect(),
            None => opened.into_iter().collect(),
        })
    }

    /// What opening a chapter of each work costs, for the ones that sell it.
    pub async fn coin_prices(&self, works: &[Uuid]) -> AppResult<HashMap<Uuid, i32>> {
        let list = repos::coins::coin_prices(&self.db, works).await?;
        Ok(list.into_iter().collect())
    }

    /// Opens a chapter for good. `coins` is the price the person agreed with.
    /// Repeating it doesn't charge again.
    pub async fn unlock_chapter(
        &self,
        actor: &Actor,
        id: Uuid,
        coins: i32,
    ) -> AppResult<(Chapter, Balance)> {
        let user = actor.require_user()?;
        self.rate_limiter
            .hit(&format!("unlock:{user}"), policy::UNLOCKS_PER_USER)?;
        // also refuses what the person can't see
        let chapter = self
            .get_chapter(actor, id)
            .await?
            .ok_or(AppError::NotFound("chapter"))?;
        let mut tx = self.db.begin().await?;
        // one at a time for each person: the balance can't be used twice
        repos::billing::lock_user(&mut tx, user).await?;
        let balance = repos::coins::balance(&mut *tx, user).await?;
        if !repos::coins::unlocked(&mut *tx, user, &[id])
            .await?
            .is_empty()
        {
            return Ok((chapter, balance));
        }
        if repos::billing::access_until(&mut *tx, user)
            .await?
            .is_some()
        {
            return Err(AppError::Conflict("subscribers already read it".into()));
        }
        let price = repos::coins::price_to_open(&mut tx, id)
            .await?
            .ok_or_else(|| AppError::Conflict("the chapter is not sold".into()))?;
        if price != coins {
            return Err(AppError::Conflict("the price changed".into()));
        }
        let (bought, given) = balance
            .split(price)
            .ok_or_else(|| AppError::Conflict("not enough coins".into()))?;
        repos::coins::add_unlock(&mut *tx, user, id, bought, given).await?;
        let entry = NewEntry {
            bought: -bought,
            given: -given,
            chapter: Some(id),
            ..Default::default()
        };
        repos::coins::add_entry(&mut *tx, user, CoinEntryKind::Unlock, entry).await?;
        tx.commit().await?;
        let left = Balance {
            bought: balance.bought - i64::from(bought),
            given: balance.given - i64::from(given),
        };
        Ok((chapter, left))
    }

    // ----- wallet ---------------------------------------------------------------

    pub async fn my_coins(&self, actor: &Actor) -> AppResult<Wallet> {
        let user = actor.require_user()?;
        let (balance, orders) = tokio::try_join!(
            repos::coins::balance(&self.db, user),
            repos::billing::orders_of(&self.db, user, true),
        )?;
        Ok(Wallet { balance, orders })
    }

    async fn statement(&self, user: Uuid, page: PageRequest) -> AppResult<Page<CoinEntry>> {
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::coins::entries(&self.db, user, after, size + 1),
            repos::coins::entry_count(&self.db, user),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |e| encode_cursor(&TimeCursor(e.created_at, e.id)),
            |e| e,
        ))
    }

    /// The person doesn't see who of the team made an entry.
    pub async fn my_coin_entries(
        &self,
        actor: &Actor,
        page: PageRequest,
    ) -> AppResult<Page<CoinEntry>> {
        let user = actor.require_user()?;
        let mut page = self.statement(user, page).await?;
        for entry in &mut page.items {
            entry.made_by = None;
        }
        Ok(page)
    }

    // ----- the panel ------------------------------------------------------------

    pub async fn all_packages(&self, actor: &Actor) -> AppResult<Vec<CoinPackage>> {
        actor.require(Permission::BillingManage)?;
        Ok(repos::coins::packages(&self.db, true).await?)
    }

    /// What was already sold keeps its coins and price.
    pub async fn save_package(&self, actor: &Actor, input: PackageInput) -> AppResult<CoinPackage> {
        actor.require(Permission::BillingManage)?;
        let name = input.name.trim().to_string();
        validate_len("name", &name, 1, 60)?;
        if !(1..=100_000).contains(&input.coins) {
            return Err(AppError::validation("coins", "must be 1 to 100000"));
        }
        if !(100..=1_000_000).contains(&input.price_cents) {
            return Err(AppError::validation("priceCents", "must be 100 to 1000000"));
        }
        let mut tx = self.db.begin().await?;
        let p = repos::coins::save_package(
            &mut *tx,
            input.id,
            &name,
            input.coins,
            input.price_cents,
            input.is_active,
        )
        .await?
        .ok_or(AppError::NotFound("package"))?;
        audit::record(
            &mut *tx,
            actor,
            if input.id.is_some() { "coin_package.updated" } else { "coin_package.created" },
            "coin_package",
            Some(p.id),
            json!({ "name": p.name, "coins": p.coins, "priceCents": p.price_cents, "isActive": p.is_active }),
        )
        .await?;
        tx.commit().await?;
        Ok(p)
    }

    /// The balance and the statement of a person.
    pub async fn coins_of(
        &self,
        actor: &Actor,
        username: &str,
        page: PageRequest,
    ) -> AppResult<(Balance, Page<CoinEntry>)> {
        actor.require(Permission::BillingManage)?;
        let user = repos::users::find_by_login(&self.db, username.trim())
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let balance = repos::coins::balance(&self.db, user.id).await?;
        Ok((balance, self.statement(user.id, page).await?))
    }

    /// Gives coins, or takes them (below zero): the given ones first, and
    /// never more than there are.
    pub async fn adjust_coins(
        &self,
        actor: &Actor,
        username: &str,
        coins: i32,
        note: &str,
    ) -> AppResult<Balance> {
        let by = actor.require(Permission::BillingManage)?;
        if coins == 0 || !(-100_000..=100_000).contains(&coins) {
            return Err(AppError::validation("coins", "must be 1 to 100000"));
        }
        let note = note.trim();
        if note.is_empty() || note.chars().count() > 200 {
            return Err(AppError::validation(
                "note",
                "must have 1 to 200 characters",
            ));
        }
        let user = repos::users::find_by_login(&self.db, username.trim())
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let mut tx = self.db.begin().await?;
        repos::billing::lock_user(&mut tx, user.id).await?;
        let (kind, bought, given) = if coins > 0 {
            (CoinEntryKind::Courtesy, 0, coins)
        } else {
            let (bought, given) = repos::coins::balance(&mut *tx, user.id)
                .await?
                .split(-coins)
                .ok_or_else(|| AppError::Conflict("not enough coins".into()))?;
            (CoinEntryKind::Correction, -bought, -given)
        };
        let entry = NewEntry {
            bought,
            given,
            made_by: Some(by),
            note,
            ..Default::default()
        };
        repos::coins::add_entry(&mut *tx, user.id, kind, entry).await?;
        audit::record(
            &mut *tx,
            actor,
            "coins.adjusted",
            "user",
            Some(user.id),
            json!({ "coins": coins, "note": note }),
        )
        .await?;
        let balance = repos::coins::balance(&mut *tx, user.id).await?;
        tx.commit().await?;
        Ok(balance)
    }

    /// Chapters most opened with coins in the last 30 days.
    pub async fn most_opened(&self, actor: &Actor) -> AppResult<Vec<OpenedChapter>> {
        actor.require(Permission::BillingManage)?;
        Ok(repos::coins::most_opened(&self.db, 30, 20).await?)
    }
}
