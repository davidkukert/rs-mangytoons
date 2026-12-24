//! Access sold by period, paid with Pix on the page of a provider.
//!
//! A payment only counts after the provider itself confirms it: notices and
//! the return of the person just say when to ask.

use chrono::{Duration, Utc};
use domain::{
    billing::{
        is_valid_document, BillingSettings, CoinEntryKind, CoinPackage, Order, OrderStatus,
        PaidChapters, Plan, TERMS_VERSION,
    },
    validation::validate_len,
    FieldError, Permission, Timestamp,
};
pub use infrastructure::repos::billing::{Courtesy, Sale, Totals};
use infrastructure::repos::{billing::Item, coins::NewEntry};
use infrastructure::{
    mailer::Email,
    payments::{Checkout, Payment, PaymentState},
    repos,
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

/// How long a page to pay is good for.
const CHECKOUT_HOURS: i64 = 24;
/// The next charge is made, and the person told, this long before the end.
const RENEW_DAYS: i32 = 5;
const BATCH: i64 = 20;

/// What a visitor can buy and from whom.
pub struct Offer {
    pub open: bool,
    /// Payments are pretended: no money moves.
    pub test: bool,
    pub plans: Vec<Plan>,
    pub packages: Vec<CoinPackage>,
    pub seller: Option<BillingSettings>,
}

pub struct Subscription {
    pub access_until: Option<Timestamp>,
    pub renewal: Option<Plan>,
    pub orders: Vec<Order>,
}

pub struct PlanInput {
    pub id: Option<Uuid>,
    pub name: String,
    pub days: i32,
    pub price_cents: i32,
    pub is_active: bool,
}

/// `990` as `R$ 9,90`.
pub fn money(cents: i32) -> String {
    format!("R$ {},{:02}", cents / 100, cents % 100)
}

pub(crate) fn provider_error(e: String) -> AppError {
    tracing::error!(error = %e, "payment provider");
    AppError::Conflict("the payment provider did not answer".into())
}

fn missing(s: &BillingSettings) -> Vec<FieldError> {
    [
        ("sellerName", s.seller_name.is_empty()),
        ("sellerDocument", !is_valid_document(&s.seller_document)),
        ("sellerAddress", s.seller_address.is_empty()),
        ("sellerEmail", !s.seller_email.contains('@')),
    ]
    .into_iter()
    .filter(|(_, bad)| *bad)
    .map(|(field, _)| FieldError {
        field: field.into(),
        message: "required to sell".into(),
    })
    .collect()
}

impl App {
    // ----- reading ----------------------------------------------------------

    // ----- buying -----------------------------------------------------------

    pub async fn offer(&self) -> AppResult<Offer> {
        let s = repos::billing::settings(&self.db).await?;
        let (plans, packages) = tokio::try_join!(
            repos::billing::plans(&self.db, false),
            repos::coins::packages(&self.db, false),
        )?;
        let open = s.sales_enabled
            && self.payments.available()
            && !(plans.is_empty() && packages.is_empty());
        Ok(Offer {
            open,
            test: self.payments.pretends(),
            plans: if open { plans } else { Vec::new() },
            packages: if open { packages } else { Vec::new() },
            // also with the sales off: who bought before can still need them
            seller: Some(s).filter(|s| missing(s).is_empty()),
        })
    }

    pub async fn my_subscription(&self, actor: &Actor) -> AppResult<Subscription> {
        let user = actor.require_user()?;
        let (access_until, renewal, orders) = tokio::try_join!(
            repos::billing::access_until(&self.db, user),
            repos::billing::renewal(&self.db, user),
            repos::billing::orders_of(&self.db, user, false),
        )?;
        Ok(Subscription {
            access_until,
            renewal,
            orders,
        })
    }

    async fn plan_on_sale(&self, id: Uuid) -> AppResult<Plan> {
        let offer = self.offer().await?;
        offer
            .plans
            .into_iter()
            .find(|p| p.id == id)
            .ok_or(AppError::NotFound("plan"))
    }

    /// A purchase with its page to pay.
    async fn new_order(
        &self,
        user: Uuid,
        item: Item<'_>,
        renewal_until: Option<Timestamp>,
    ) -> AppResult<Order> {
        if let Some(o) = repos::billing::reusable_order(&self.db, user, item).await? {
            return Ok(o);
        }
        let expires_at =
            renewal_until.unwrap_or_else(|| Utc::now() + Duration::hours(CHECKOUT_HOURS));
        let id = domain::new_id();
        let order = repos::billing::insert_order(
            &self.db,
            id,
            user,
            item,
            renewal_until.is_some(),
            TERMS_VERSION,
            expires_at,
        )
        .await?;
        let page = match item {
            Item::Plan(_) => "assinatura",
            Item::Coins(_) => "moedas",
        };
        let page = self
            .payments
            .checkout(&Checkout {
                order_id: id,
                title: format!("Mangytoons: {}", item.name()),
                amount_cents: order.price_cents,
                expires_at,
                back_url: self.reader_url(&format!("/{page}?pedido={id}")),
            })
            .await;
        match page {
            Ok(url) => Ok(repos::billing::set_checkout(&self.db, id, &url).await?),
            Err(e) => {
                repos::billing::delete_order(&self.db, id).await?;
                Err(provider_error(e))
            }
        }
    }

    /// Buying needs the terms accepted; `renew` also turns the renewal on.
    pub async fn buy(
        &self,
        actor: &Actor,
        plan: Uuid,
        renew: bool,
        accepts_terms: bool,
    ) -> AppResult<Order> {
        let user = actor.require_user()?;
        if !accepts_terms {
            return Err(AppError::validation("acceptsTerms", "required"));
        }
        self.rate_limiter
            .hit(&format!("buy:{user}"), policy::PURCHASES_PER_USER)?;
        let plan = self.plan_on_sale(plan).await?;
        let order = self.new_order(user, Item::Plan(&plan), None).await?;
        repos::billing::set_renewal(&self.db, user, renew.then_some(plan.id)).await?;
        Ok(order)
    }

    pub async fn buy_coins(
        &self,
        actor: &Actor,
        package: Uuid,
        accepts_terms: bool,
    ) -> AppResult<Order> {
        let user = actor.require_user()?;
        if !accepts_terms {
            return Err(AppError::validation("acceptsTerms", "required"));
        }
        self.rate_limiter
            .hit(&format!("buy:{user}"), policy::PURCHASES_PER_USER)?;
        let offer = self.offer().await?;
        let package = offer.packages.into_iter().find(|p| p.id == package);
        let package = package.ok_or(AppError::NotFound("package"))?;
        self.new_order(user, Item::Coins(&package), None).await
    }

    /// Asks the provider about a purchase of the actor.
    pub async fn check_order(&self, actor: &Actor, id: Uuid) -> AppResult<Order> {
        let user = actor.require_user()?;
        let own = |o: Option<Order>| {
            o.filter(|o| o.user_id == Some(user))
                .ok_or(AppError::NotFound("order"))
        };
        let order = own(repos::billing::order(&self.db, id).await?)?;
        if order.status != OrderStatus::Open {
            return Ok(order);
        }
        self.rate_limiter
            .hit(&format!("order:{user}"), policy::ORDER_CHECKS_PER_USER)?;
        self.sync_order(&order).await?;
        own(repos::billing::order(&self.db, id).await?)
    }

    pub async fn set_renewal(&self, actor: &Actor, plan: Option<Uuid>) -> AppResult<()> {
        let user = actor.require_user()?;
        if let Some(id) = plan {
            self.plan_on_sale(id).await?;
        }
        Ok(repos::billing::set_renewal(&self.db, user, plan).await?)
    }

    /// The buyer gives up within the time of the law: everything goes back.
    pub async fn regret_order(&self, actor: &Actor, id: Uuid) -> AppResult<Order> {
        let user = actor.require_user()?;
        let order = repos::billing::order(&self.db, id)
            .await?
            .filter(|o| o.user_id == Some(user))
            .ok_or(AppError::NotFound("order"))?;
        if matches!(order.status, OrderStatus::Refunding | OrderStatus::Refunded) {
            return Ok(order);
        }
        if !order.can_regret(Utc::now()) {
            return Err(AppError::Conflict(
                "the time to give up is over, or the coins were used".into(),
            ));
        }
        self.refund(actor, id, "desistência em até 7 dias", true)
            .await
    }

    // ----- money --------------------------------------------------------------

    /// Ends the access and sends the money back; if the provider fails, the
    /// periodic job insists.
    /// `unspent`: only if the coins of the purchase are still there.
    async fn refund(
        &self,
        actor: &Actor,
        id: Uuid,
        reason: &str,
        unspent: bool,
    ) -> AppResult<Order> {
        let mut tx = self.db.begin().await?;
        let order = repos::billing::lock_order(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound("order"))?;
        match order.status {
            OrderStatus::Paid => {}
            OrderStatus::Refunding | OrderStatus::Refunded => return Ok(order),
            _ => return Err(AppError::Conflict("the order was not paid".into())),
        }
        if unspent && order.coins > 0 {
            // nobody spends them from here on
            if let Some(user) = order.user_id {
                repos::billing::lock_user(&mut tx, user).await?;
                let have = repos::coins::balance(&mut *tx, user).await?.bought;
                if have < i64::from(order.coins) {
                    return Err(AppError::Conflict("the coins were used".into()));
                }
            }
        }
        self.take_back(&mut tx, &order).await?;
        let order =
            repos::billing::set_refund(&mut *tx, id, OrderStatus::Refunding, Some(reason)).await?;
        audit::record(
            &mut *tx,
            actor,
            "order.refunded",
            "order",
            Some(id),
            json!({ "priceCents": order.price_cents, "reason": reason }),
        )
        .await?;
        tx.commit().await?;
        if let Err(e) = self.finish_refund(&order).await {
            tracing::warn!(error = %e, order = %id, "refund not done yet");
        }
        repos::billing::order(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("order"))
    }

    /// Gives what was bought. Lock the user first.
    pub(crate) async fn give_order(
        &self,
        tx: &mut infrastructure::db::PgConnection,
        order: &Order,
        user: Uuid,
    ) -> AppResult<()> {
        if order.coins > 0 {
            let entry = NewEntry {
                bought: order.coins,
                order: Some(order.id),
                ..Default::default()
            };
            repos::coins::add_entry(tx, user, CoinEntryKind::Purchase, entry).await?;
        } else {
            repos::billing::add_period(tx, user, order.days, Some(order.id), None, "").await?;
        }
        Ok(())
    }

    /// Ends the access or takes the coins, also the ones already used: the
    /// balance may go below zero.
    async fn take_back(
        &self,
        tx: &mut infrastructure::db::PgConnection,
        order: &Order,
    ) -> AppResult<()> {
        if let Some(user) = order.user_id {
            repos::billing::lock_user(tx, user).await?;
            if order.coins > 0 {
                let entry = NewEntry {
                    bought: -order.coins,
                    order: Some(order.id),
                    ..Default::default()
                };
                repos::coins::add_entry(tx, user, CoinEntryKind::Refund, entry).await?;
                return Ok(());
            }
            // what comes back is not bought again by itself
            repos::billing::set_renewal(&mut *tx, user, None).await?;
        }
        if let Some(period) = repos::billing::period_of_order(&mut *tx, order.id).await? {
            repos::billing::end_period(tx, period).await?;
        }
        Ok(())
    }

    async fn finish_refund(&self, order: &Order) -> AppResult<()> {
        // the owner of the wallet sends it back, by hand
        if self.payments.chain().is_some() {
            return Ok(());
        }
        let payment = order.payment_ref.as_deref().unwrap_or_default();
        // done by hand at the provider, or by us before a failure here
        let done = matches!(
            self.payments.find(payment).await.map_err(provider_error)?,
            Some(p) if p.state == PaymentState::Returned
        );
        if !done {
            self.payments
                .refund(payment)
                .await
                .map_err(provider_error)?;
        }
        let order =
            repos::billing::set_refund(&self.db, order.id, OrderStatus::Refunded, None).await?;
        self.receipt(&order, true).await;
        Ok(())
    }

    /// A notice of the provider about a payment.
    pub async fn payment_changed(&self, reference: &str) -> AppResult<()> {
        let Some(p) = self
            .payments
            .find(reference)
            .await
            .map_err(provider_error)?
        else {
            return Ok(());
        };
        self.apply_payment(&p).await
    }

    async fn sync_order(&self, order: &Order) -> AppResult<()> {
        if self.payments.chain().is_some() {
            return match self.read_payments().await? {
                true => Ok(()),
                // it must not expire before everything is read
                false => Err(provider_error("not everything was read".into())),
            };
        }
        for p in self
            .payments
            .of_order(order.id)
            .await
            .map_err(provider_error)?
        {
            self.apply_payment(&p).await?;
        }
        Ok(())
    }

    /// Brings the purchase up to what the provider says. Repeating changes
    /// nothing.
    async fn apply_payment(&self, p: &Payment) -> AppResult<()> {
        let Some(id) = p.order_id else { return Ok(()) };
        if p.state == PaymentState::Other {
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        let Some(order) = repos::billing::lock_order(&mut tx, id).await? else {
            return Ok(());
        };
        let same = order.payment_ref.as_deref() == Some(p.reference.as_str());
        match (p.state, order.status) {
            (PaymentState::Approved, OrderStatus::Open | OrderStatus::Expired) => {
                let user = match order.user_id {
                    Some(u) if repos::billing::lock_user(&mut tx, u).await? => Some(u),
                    _ => None,
                };
                let paid = repos::billing::mark_paid(&mut *tx, id, &p.reference).await?;
                // the wrong amount, or nobody to give it to: the money goes back
                let Some(user) = user.filter(|_| p.amount_cents == order.price_cents) else {
                    let why = "pagamento sem conta ou com valor diferente";
                    let order =
                        repos::billing::set_refund(&mut *tx, id, OrderStatus::Refunding, Some(why))
                            .await?;
                    tx.commit().await?;
                    tracing::warn!(order = %id, "payment returned: no account or wrong amount");
                    return self.finish_refund(&order).await;
                };
                self.give_order(&mut tx, &order, user).await?;
                tx.commit().await?;
                self.receipt(&paid, false).await;
            }
            // paid twice: the second one goes back
            (PaymentState::Approved, _) if !same => {
                tx.commit().await?;
                tracing::warn!(order = %id, "paid twice: returning the second payment");
                self.payments
                    .refund(&p.reference)
                    .await
                    .map_err(provider_error)?;
            }
            // by hand at the provider, or a dispute
            (PaymentState::Returned, OrderStatus::Paid) if same => {
                self.take_back(&mut tx, &order).await?;
                repos::billing::set_refund(
                    &mut *tx,
                    id,
                    OrderStatus::Refunded,
                    Some("devolvido pelo provedor"),
                )
                .await?;
                tx.commit().await?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Confirms by e-mail, with what the law asks for. Failing is not fatal:
    /// the page shows the same.
    pub(crate) async fn receipt(&self, order: &Order, refunded: bool) {
        if !self.mailer.available() {
            return;
        }
        let Some(user) = order.user_id else { return };
        let (Ok(Some(user)), Ok(s)) = tokio::join!(
            repos::users::find_by_id(&self.db, user),
            repos::billing::settings(&self.db)
        ) else {
            return;
        };
        let price = money(order.price_cents);
        let coins = order.coins > 0;
        let page = self.reader_url(if coins { "/moedas" } else { "/assinatura" });
        let what = match coins {
            true => format!("{} moedas", order.coins),
            false => format!("{} dias de acesso", order.days),
        };
        let condition = match coins {
            true => ", se ainda tiver todas as moedas desta compra,",
            false => "",
        };
        let (subject, text) = if refunded {
            (
                "Seu dinheiro foi devolvido",
                format!(
                    "Devolvemos {price} da compra \"{}\", pelo mesmo meio do pagamento.",
                    order.plan_name
                ),
            )
        } else {
            (
                "Pagamento confirmado",
                format!(
                    "Recebemos {price} por \"{}\": {what}.\n\nVocê pode desistir em até 7 dias{condition} e \
                     receber tudo de volta, na mesma página da compra: {page}\n\nTermos: {}",
                    order.plan_name,
                    self.reader_url("/termos"),
                ),
            )
        };
        let body = format!(
            "Olá, {}!\n\n{text}\n\nPedido {}\n\n--\n{} · {}\n{}\n{}",
            user.display_name,
            order.id,
            s.seller_name,
            s.seller_document,
            s.seller_address,
            s.seller_email
        );
        if let Err(e) = self
            .mailer
            .send(Email::new(user.email, subject, body))
            .await
        {
            tracing::warn!(error = %e, order = %order.id, "receipt not sent");
        }
    }

    // ----- periodic work ----------------------------------------------------------

    /// Asks about unpaid purchases and refunds, makes the next charges and
    /// tells who is about to lose the access. Safe on several instances.
    pub async fn billing_upkeep(&self) -> AppResult<()> {
        if self.payments.chain().is_some() {
            // also with no open purchase: someone may pay an old one
            if let Err(e) = self.read_payments().await {
                tracing::warn!(error = %e, "payments of the network not read");
            }
        }
        if self.payments.available() {
            for order in repos::billing::take_checks(&self.db, BATCH).await? {
                let done = match order.status {
                    OrderStatus::Refunding => self.finish_refund(&order).await,
                    _ => match self.sync_order(&order).await {
                        Ok(()) => repos::billing::expire(&self.db, order.id)
                            .await
                            .map_err(Into::into),
                        e => e,
                    },
                };
                if let Err(e) = done {
                    tracing::warn!(error = %e, order = %order.id, "order not checked");
                }
            }
        }
        for (user, end) in repos::billing::ending(&self.db, RENEW_DAYS).await? {
            if let Err(e) = self.warn_ending(user, end).await {
                tracing::warn!(error = %e, "renewal not ready");
            }
        }
        Ok(())
    }

    async fn warn_ending(&self, user: Uuid, end: Timestamp) -> AppResult<()> {
        let mut tx = self.db.begin().await?;
        if !repos::billing::claim_ending(&mut tx, user).await? {
            return Ok(());
        }
        if let Some(plan) = repos::billing::renewal(&self.db, user).await? {
            match self.plan_on_sale(plan.id).await {
                // some days after the end too
                Ok(plan) => {
                    self.new_order(user, Item::Plan(&plan), Some(end + Duration::days(3)))
                        .await?;
                }
                // not sold any more: the person just hears about the end
                Err(AppError::NotFound(_)) => {}
                Err(e) => return Err(e),
            }
        }
        repos::billing::lock_user(&mut tx, user).await?;
        repos::billing::warn_ending(&mut tx, user).await?;
        tx.commit().await?;
        Ok(())
    }

    // ----- the panel ----------------------------------------------------------------

    pub async fn billing_settings(&self, actor: &Actor) -> AppResult<BillingSettings> {
        actor.require(Permission::BillingManage)?;
        Ok(repos::billing::settings(&self.db).await?)
    }

    pub async fn save_billing_settings(
        &self,
        actor: &Actor,
        mut s: BillingSettings,
    ) -> AppResult<BillingSettings> {
        actor.require(Permission::BillingManage)?;
        for (field, value, max) in [
            ("sellerName", &mut s.seller_name, 200),
            ("sellerDocument", &mut s.seller_document, 20),
            ("sellerAddress", &mut s.seller_address, 300),
            ("sellerEmail", &mut s.seller_email, 254),
        ] {
            *value = value.trim().to_string();
            if value.chars().count() > max {
                return Err(AppError::validation(field, "too long"));
            }
        }
        if s.sales_enabled {
            let missing = missing(&s);
            if !missing.is_empty() {
                return Err(AppError::Validation(missing));
            }
            if !self.payments.available() {
                return Err(AppError::Conflict(
                    "no payment provider is configured".into(),
                ));
            }
        }
        let mut tx = self.db.begin().await?;
        let before = repos::billing::settings(&mut *tx).await?;
        repos::billing::save_settings(&mut *tx, &s).await?;
        audit::record(
            &mut *tx,
            actor,
            "billing.settings_changed",
            "billing",
            None,
            // whoever reads the audit doesn't need the document and address
            json!({ "salesEnabled": { "from": before.sales_enabled, "to": s.sales_enabled } }),
        )
        .await?;
        tx.commit().await?;
        Ok(s)
    }

    pub async fn all_plans(&self, actor: &Actor) -> AppResult<Vec<Plan>> {
        actor.require(Permission::BillingManage)?;
        Ok(repos::billing::plans(&self.db, true).await?)
    }

    /// What was already sold keeps its days and price.
    pub async fn save_plan(&self, actor: &Actor, input: PlanInput) -> AppResult<Plan> {
        actor.require(Permission::BillingManage)?;
        let name = input.name.trim().to_string();
        validate_len("name", &name, 1, 60)?;
        let mut errors = Vec::new();
        if !(1..=400).contains(&input.days) {
            errors.push(FieldError {
                field: "days".into(),
                message: "must be 1 to 400".into(),
            });
        }
        if !(100..=1_000_000).contains(&input.price_cents) {
            errors.push(FieldError {
                field: "priceCents".into(),
                message: "must be 100 to 1000000".into(),
            });
        }
        if !errors.is_empty() {
            return Err(AppError::Validation(errors));
        }
        let mut tx = self.db.begin().await?;
        let plan = repos::billing::save_plan(
            &mut *tx,
            input.id,
            &name,
            input.days,
            input.price_cents,
            input.is_active,
        )
        .await?
        .ok_or(AppError::NotFound("plan"))?;
        audit::record(
            &mut *tx,
            actor,
            if input.id.is_some() { "plan.updated" } else { "plan.created" },
            "plan",
            Some(plan.id),
            json!({ "name": plan.name, "days": plan.days, "priceCents": plan.price_cents, "isActive": plan.is_active }),
        )
        .await?;
        tx.commit().await?;
        Ok(plan)
    }

    pub async fn billing_totals(&self, actor: &Actor) -> AppResult<Totals> {
        actor.require(Permission::BillingManage)?;
        Ok(repos::billing::totals(&self.db).await?)
    }

    /// What was paid; `search` is a username or the number of a payment.
    pub async fn sales(
        &self,
        actor: &Actor,
        status: Option<OrderStatus>,
        search: &str,
        page: PageRequest,
    ) -> AppResult<Page<Sale>> {
        actor.require(Permission::BillingManage)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let search = search.trim();
        let (rows, total) = tokio::try_join!(
            repos::billing::sales(&self.db, status, search, after, size + 1),
            repos::billing::sale_count(&self.db, status, search),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |s| encode_cursor(&TimeCursor(s.order.created_at, s.order.id)),
            |s| s,
        ))
    }

    /// Any time, by the team.
    pub async fn refund_order(&self, actor: &Actor, id: Uuid, reason: &str) -> AppResult<Order> {
        actor.require(Permission::BillingManage)?;
        let reason = reason.trim();
        if reason.is_empty() || reason.chars().count() > 200 {
            return Err(AppError::validation(
                "reason",
                "must have 1 to 200 characters",
            ));
        }
        self.refund(actor, id, reason, false).await
    }

    pub async fn courtesies(&self, actor: &Actor) -> AppResult<Vec<Courtesy>> {
        actor.require(Permission::BillingManage)?;
        Ok(repos::billing::courtesies(&self.db).await?)
    }

    pub async fn grant_courtesy(
        &self,
        actor: &Actor,
        username: &str,
        days: i32,
        note: &str,
    ) -> AppResult<()> {
        let by = actor.require(Permission::BillingManage)?;
        if !(1..=400).contains(&days) {
            return Err(AppError::validation("days", "must be 1 to 400"));
        }
        let note = note.trim();
        if note.chars().count() > 200 {
            return Err(AppError::validation("note", "too long"));
        }
        let user = repos::users::find_by_login(&self.db, username.trim())
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let mut tx = self.db.begin().await?;
        repos::billing::lock_user(&mut tx, user.id).await?;
        let (id, _) =
            repos::billing::add_period(&mut tx, user.id, days, None, Some(by), note).await?;
        audit::record(
            &mut *tx,
            actor,
            "courtesy.granted",
            "user",
            Some(user.id),
            json!({ "days": days, "note": note, "periodId": id }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn end_courtesy(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(Permission::BillingManage)?;
        let mut tx = self.db.begin().await?;
        let user = repos::billing::courtesy_user(&mut *tx, id)
            .await?
            .ok_or(AppError::NotFound("courtesy"))?;
        repos::billing::lock_user(&mut tx, user).await?;
        if !repos::billing::end_period(&mut tx, id).await? {
            return Err(AppError::NotFound("courtesy"));
        }
        audit::record(
            &mut *tx,
            actor,
            "courtesy.ended",
            "user",
            Some(user),
            json!({ "periodId": id }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn paid_chapters(
        &self,
        actor: &Actor,
        work: Uuid,
    ) -> AppResult<Option<PaidChapters>> {
        actor.require(Permission::BillingManage)?;
        Ok(repos::billing::paid_chapters(&self.db, work).await?)
    }

    /// New chapters of the work are paid: for some days, or until someone
    /// frees them. `authorized`: the owner of the work allows paid use.
    pub async fn set_paid_chapters(
        &self,
        actor: &Actor,
        work: Uuid,
        paid: Option<PaidChapters>,
        authorized: bool,
    ) -> AppResult<()> {
        let by = actor.require(Permission::BillingManage)?;
        if let Some(p) = paid {
            if p.days.is_some_and(|d| !(1..=90).contains(&d)) {
                return Err(AppError::validation("days", "must be 1 to 90"));
            }
            if p.coins.is_some_and(|c| !(1..=10_000).contains(&c)) {
                return Err(AppError::validation("coins", "must be 1 to 10000"));
            }
            if !authorized {
                return Err(AppError::validation("authorized", "required"));
            }
        }
        repos::works::find_by_id(&self.db, work)
            .await?
            .ok_or(AppError::NotFound("work"))?;
        let mut tx = self.db.begin().await?;
        let before = repos::billing::paid_chapters(&mut *tx, work).await?;
        repos::billing::set_paid_chapters(&mut tx, work, paid, by).await?;
        audit::record(
            &mut *tx,
            actor,
            "work.early_access_changed",
            "work",
            Some(work),
            json!({ "paid": { "from": before, "to": paid } }),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Published chapters become paid as the new ones are. Returns how many.
    pub async fn hold_chapters(
        &self,
        actor: &Actor,
        work: Uuid,
        chapters: &[Uuid],
    ) -> AppResult<usize> {
        actor.require(Permission::BillingManage)?;
        if chapters.is_empty() || chapters.len() > 500 {
            return Err(AppError::validation("chapterIds", "must have 1 to 500"));
        }
        if repos::billing::paid_chapters(&self.db, work)
            .await?
            .is_none()
        {
            return Err(AppError::Conflict(
                "the work does not have paid chapters".into(),
            ));
        }
        if !repos::billing::settings(&self.db).await?.sales_enabled {
            return Err(AppError::Conflict("the sales are off".into()));
        }
        let mut tx = self.db.begin().await?;
        let held = repos::billing::hold_published(&mut tx, work, chapters).await?;
        if !held.is_empty() {
            audit::record(
                &mut *tx,
                actor,
                "work.chapters_held",
                "work",
                Some(work),
                json!({ "chapters": held }),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(held.len())
    }

    pub async fn free_chapter(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(Permission::BillingManage)?;
        let mut tx = self.db.begin().await?;
        if repos::billing::free_chapter(&mut *tx, id).await? {
            audit::record(
                &mut *tx,
                actor,
                "chapter.freed",
                "chapter",
                Some(id),
                json!({}),
            )
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn money_in_reais() {
        assert_eq!(super::money(990), "R$ 9,90");
        assert_eq!(super::money(10005), "R$ 100,05");
    }
}
