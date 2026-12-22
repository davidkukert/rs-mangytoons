//! Notices by push and in a daily e-mail: who wants them, the queue and what
//! the panel shows about it.

use std::fmt::Write;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use chrono::{DateTime, Duration, NaiveTime, Utc};
use domain::{
    content::display_number,
    notification::{DeliveryStatus, NotificationChannel, NotificationKind},
    Permission,
};
pub use infrastructure::repos::deliveries::Problem;
use infrastructure::{
    crypto,
    mailer::Email,
    push::{self, PushError, PushTarget},
    repos::{
        self,
        deliveries::{Delivery, NoticeLine},
    },
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

/// The digest closes at 11:00 UTC, 8:00 in Brasília.
const DIGEST_HOUR_UTC: u32 = 11;
const CONFIRMATION_DAYS: i64 = 3;
const MAX_ATTEMPTS: i32 = 5;
const BATCH: i64 = 20;
/// Notices in one e-mail; the rest is a number.
const DIGEST_LINES: usize = 40;

/// What the viewer can use here.
pub struct DeliveryOptions {
    /// `None`: push is off in this site.
    pub push_public_key: Option<String>,
    /// This browser gets push messages.
    pub push_here: bool,
    /// The site can send e-mails.
    pub email_available: bool,
    pub email_confirmed: bool,
}

pub struct DeliveryOverview {
    pub push_available: bool,
    pub email_available: bool,
    /// Browsers with push on, and people who get the digest.
    pub browsers: i64,
    pub readers: i64,
    /// In the last 7 days.
    pub totals: Vec<(NotificationChannel, DeliveryStatus, i64)>,
}

enum Outcome {
    Sent,
    /// Read, unwanted or gone in the meantime.
    Nothing,
    Again(String),
    Never(String),
}

/// The last time a digest should have closed.
pub fn digest_cutoff(now: DateTime<Utc>) -> DateTime<Utc> {
    let hour = NaiveTime::from_hms_opt(DIGEST_HOUR_UTC, 0, 0).unwrap_or_default();
    let today = now.date_naive().and_time(hour).and_utc();
    if today <= now {
        today
    } else {
        today - Duration::days(1)
    }
}

/// Title, text and page of a notice, as in the reader.
fn describe(n: &NoticeLine) -> (String, String, String) {
    let someone = || n.actor.clone().unwrap_or_else(|| "Alguém".into());
    let id = |v: Option<Uuid>| v.unwrap_or_default();
    let place = match n.list_id {
        Some(l) => format!("/listas/{l}"),
        None => format!("/ler/{}", id(n.chapter_id)),
    };
    let title = n
        .list_title
        .clone()
        .or_else(|| n.work_title.clone())
        .unwrap_or_else(|| "Mangytoons".into());
    match n.kind {
        NotificationKind::NewChapter => {
            let number = display_number(n.chapter_number.unwrap_or_default());
            (title, format!("Capítulo {number} disponível"), place)
        }
        NotificationKind::CommentReply => (
            title,
            format!("{} respondeu ao seu comentário", someone()),
            format!("{place}?comentario={}", id(n.thread_id)),
        ),
        NotificationKind::AccessEnding => (
            title,
            "Seu acesso de assinante termina em breve".into(),
            "/assinatura".into(),
        ),
        _ => (title, format!("{} publicou esta lista", someone()), place),
    }
}

/// Errors are shown in the panel: without the address of the person.
fn clean_error(error: &str, address: &str) -> String {
    let e = error.replace(address, "<endereço>");
    e.chars().take(300).collect()
}

impl App {
    pub(crate) fn reader_url(&self, path: &str) -> String {
        format!(
            "{}{path}",
            self.settings.reader_public_url.trim_end_matches('/')
        )
    }

    pub async fn delivery_options(&self, actor: &Actor) -> AppResult<DeliveryOptions> {
        let user = actor.require_user()?;
        let push_here = match actor.session_id {
            Some(s) => repos::deliveries::has_browser(&self.db, s).await?,
            None => false,
        };
        Ok(DeliveryOptions {
            push_public_key: self.push.public_key(),
            push_here,
            email_available: self.mailer.available(),
            email_confirmed: repos::deliveries::email_confirmed(&self.db, user).await?,
        })
    }

    // ----- push -----------------------------------------------------------

    /// This browser gets the messages while the session lasts. The keys come
    /// in base64url, as the browser gives them.
    pub async fn save_push_browser(
        &self,
        actor: &Actor,
        endpoint: &str,
        p256dh: &str,
        auth: &str,
    ) -> AppResult<()> {
        let user = actor.require_user()?;
        let session = actor.session_id.ok_or(AppError::Unauthenticated)?;
        if self.push.public_key().is_none() {
            return Err(AppError::Conflict("push is not configured".into()));
        }
        self.rate_limiter
            .hit(&format!("push:{user}"), policy::PUSH_PER_USER)?;
        let decode = |v: &str| B64.decode(v.trim_end_matches('=')).unwrap_or_default();
        let target = PushTarget {
            endpoint: endpoint.into(),
            p256dh: decode(p256dh),
            auth: decode(auth),
        };
        if endpoint.len() > 1000 || !push::is_valid_target(&target) {
            return Err(AppError::validation("endpoint", "unknown push service"));
        }
        let mut tx = self.db.begin().await?;
        repos::deliveries::save_browser(&mut tx, session, &target).await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn remove_push_browser(&self, actor: &Actor) -> AppResult<()> {
        actor.require_user()?;
        if let Some(session) = actor.session_id {
            repos::deliveries::remove_browser(&self.db, session).await?;
        }
        Ok(())
    }

    // ----- e-mail ---------------------------------------------------------

    /// Sends the link that confirms the address of the account. Does nothing
    /// when it is confirmed.
    pub async fn send_email_confirmation(&self, actor: &Actor) -> AppResult<()> {
        let user = actor.require_user()?;
        if !self.mailer.available() {
            return Err(AppError::Conflict("e-mail is not configured".into()));
        }
        if repos::deliveries::email_confirmed(&self.db, user).await? {
            return Ok(());
        }
        self.rate_limiter
            .hit(&format!("confirm:{user}"), policy::CONFIRMATIONS_PER_USER)?;
        let account = repos::users::find_by_id(&self.db, user)
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let token = crypto::generate_token("mail");
        repos::deliveries::ask_confirmation(
            &self.db,
            user,
            &account.email,
            &crypto::token_hash(&token),
            Utc::now() + Duration::days(CONFIRMATION_DAYS),
        )
        .await?;
        let link = self.reader_url(&format!("/emails#confirmar={token}"));
        let email = Email::new(
            account.email.clone(),
            "Confirme seu e-mail",
            format!(
                "Olá, {}!\n\nPara receber o resumo diário das suas notificações, confirme este \
                 endereço (o link vale por {CONFIRMATION_DAYS} dias):\n\n{link}\n\n\
                 Se você não pediu isto, ignore esta mensagem: nada será enviado.",
                account.display_name
            ),
        );
        self.mailer.send(email).await.map_err(|e| {
            tracing::error!(error = %clean_error(&e, &account.email), "failed to send the confirmation");
            AppError::Conflict("the e-mail could not be sent".into())
        })
    }

    /// The link works without signing in. `false`: it is not valid any more.
    pub async fn confirm_email(&self, token: &str) -> AppResult<bool> {
        Ok(repos::deliveries::confirm_email(&self.db, &crypto::token_hash(token)).await?)
    }

    /// The link of an e-mail, without signing in. Repeating changes nothing.
    pub async fn unsubscribe_emails(&self, token: &str) -> AppResult<bool> {
        let Some(user) = repos::deliveries::user_of_unsubscribe(&self.db, token).await? else {
            return Ok(false);
        };
        let mut tx = self.db.begin().await?;
        repos::deliveries::stop_emails(&mut tx, user).await?;
        tx.commit().await?;
        Ok(true)
    }

    // ----- the queue ------------------------------------------------------

    /// Puts the digests that are due in the queue. Safe on several instances.
    pub async fn enqueue_digests(&self, now: DateTime<Utc>) -> AppResult<u64> {
        if !self.mailer.available() {
            return Ok(0);
        }
        Ok(repos::deliveries::enqueue_digests(&self.db, digest_cutoff(now)).await?)
    }

    /// Sends what is due, some at a time; returns how many were taken. Safe
    /// on several instances.
    pub async fn deliver_pending(&self) -> AppResult<usize> {
        let batch = repos::deliveries::take(&self.db, BATCH).await?;
        let n = batch.len();
        let mut running = tokio::task::JoinSet::new();
        for d in batch {
            let app = self.clone();
            running.spawn(async move {
                if let Err(e) = app.deliver(&d).await {
                    // it stays in the queue
                    tracing::error!(error = %e, delivery = %d.id, "delivery interrupted");
                }
            });
        }
        while running.join_next().await.is_some() {}
        Ok(n)
    }

    async fn deliver(&self, d: &Delivery) -> AppResult<()> {
        let outcome = match d.channel {
            NotificationChannel::Email => self.deliver_digest(d).await?,
            _ => self.deliver_push(d).await?,
        };
        match outcome {
            Outcome::Sent => repos::deliveries::sent(&self.db, d.id).await?,
            Outcome::Nothing => repos::deliveries::drop_delivery(&self.db, d.id).await?,
            Outcome::Again(e) => {
                let last = d.attempts >= MAX_ATTEMPTS;
                tracing::warn!(error = %e, delivery = %d.id, last, "delivery failed");
                repos::deliveries::went_wrong(&self.db, d.id, &e, last).await?;
            }
            Outcome::Never(e) => {
                tracing::warn!(error = %e, delivery = %d.id, "delivery refused");
                repos::deliveries::went_wrong(&self.db, d.id, &e, true).await?;
            }
        }
        Ok(())
    }

    async fn deliver_push(&self, d: &Delivery) -> AppResult<Outcome> {
        let Some(notice) = repos::deliveries::lines(&self.db, d, 1).await?.pop() else {
            return Ok(Outcome::Nothing);
        };
        let (title, body, url) = describe(&notice);
        let payload = json!({ "title": title, "body": body, "url": url }).to_string();
        let mut worst = Outcome::Nothing;
        let mut sent = false;
        for target in repos::deliveries::browsers(&self.db, d.user_id).await? {
            match self.push.send(&target, payload.as_bytes()).await {
                Ok(()) => sent = true,
                Err(PushError::Gone) => {
                    repos::deliveries::forget_browser(&self.db, &target.endpoint).await?;
                }
                Err(PushError::Temporary(e)) => worst = Outcome::Again(e),
                Err(PushError::Permanent(e)) if !matches!(worst, Outcome::Again(_)) => {
                    worst = Outcome::Never(e);
                }
                Err(PushError::Permanent(_)) => {}
            }
        }
        // one browser is enough: trying again would repeat it there
        Ok(if sent { Outcome::Sent } else { worst })
    }

    async fn deliver_digest(&self, d: &Delivery) -> AppResult<Outcome> {
        let lines = repos::deliveries::lines(&self.db, d, 500).await?;
        let user = repos::users::find_by_id(&self.db, d.user_id).await?;
        let Some(user) = user.filter(|u| u.status.can_sign_in()) else {
            return Ok(Outcome::Nothing);
        };
        if lines.is_empty() || !repos::deliveries::email_confirmed(&self.db, user.id).await? {
            return Ok(Outcome::Nothing);
        }
        let mut body = format!(
            "Olá, {}!\n\nO que aconteceu desde o último resumo:\n",
            user.display_name
        );
        for (kind, heading) in [
            (NotificationKind::NewChapter, "Capítulos novos"),
            (
                NotificationKind::CommentReply,
                "Respostas aos seus comentários",
            ),
            (NotificationKind::NewList, "Listas de quem você segue"),
            (NotificationKind::AccessEnding, "Sua assinatura"),
        ] {
            let some = lines.iter().take(DIGEST_LINES).filter(|n| n.kind == kind);
            for (i, n) in some.enumerate() {
                if i == 0 {
                    let _ = write!(body, "\n{heading}\n");
                }
                let (title, text, path) = describe(n);
                let _ = write!(body, "- {title}: {text}\n  {}\n", self.reader_url(&path));
            }
        }
        if lines.len() > DIGEST_LINES {
            let more = lines.len() - DIGEST_LINES;
            let _ = write!(
                body,
                "\nE mais {more}: {}\n",
                self.reader_url("/notificacoes")
            );
        }
        let token = d.unsubscribe_token.as_deref().unwrap_or_default();
        let leave = self.reader_url(&format!("/emails#sair={token}"));
        let _ = write!(
            body,
            "\n--\nVocê recebe este resumo porque o ligou no seu perfil: {}\nParar de receber: {leave}\n",
            self.reader_url("/perfil#h-avisos")
        );
        let mut email = Email::new(user.email.clone(), "Suas novidades no Mangytoons", body);
        email.unsubscribe = Some(leave);
        Ok(match self.mailer.send(email).await {
            Ok(()) => Outcome::Sent,
            Err(e) => Outcome::Again(clean_error(&e, &user.email)),
        })
    }

    // ----- the panel ------------------------------------------------------

    pub async fn delivery_overview(&self, actor: &Actor) -> AppResult<DeliveryOverview> {
        actor.require(Permission::DeliveriesManage)?;
        let (totals, (browsers, readers)) = tokio::try_join!(
            repos::deliveries::totals(&self.db),
            repos::deliveries::audience(&self.db),
        )?;
        let mut all = Vec::new();
        for channel in [NotificationChannel::Push, NotificationChannel::Email] {
            for status in DeliveryStatus::ALL {
                let n = totals.get(&(channel, *status)).copied().unwrap_or(0);
                all.push((channel, *status, n));
            }
        }
        Ok(DeliveryOverview {
            push_available: self.push.public_key().is_some(),
            email_available: self.mailer.available(),
            browsers,
            readers,
            totals: all,
        })
    }

    /// What failed or waits for another attempt, the latest first.
    pub async fn delivery_problems(
        &self,
        actor: &Actor,
        page: PageRequest,
    ) -> AppResult<Page<Problem>> {
        actor.require(Permission::DeliveriesManage)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::deliveries::problems(&self.db, after, size + 1),
            repos::deliveries::problem_total(&self.db),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |p| encode_cursor(&TimeCursor(p.created_at, p.id)),
            |p| p,
        ))
    }

    /// Puts something that failed back in the queue.
    pub async fn retry_delivery(&self, actor: &Actor, id: Uuid) -> AppResult<()> {
        actor.require(Permission::DeliveriesManage)?;
        let mut tx = self.db.begin().await?;
        if !repos::deliveries::retry(&mut *tx, id).await? {
            return Err(AppError::NotFound("delivery"));
        }
        audit::record(
            &mut *tx,
            actor,
            "delivery.retried",
            "delivery",
            Some(id),
            json!({}),
        )
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// A message to the actor's own address, to check the mail server.
    /// Returns what went wrong.
    pub async fn send_test_email(&self, actor: &Actor) -> AppResult<Option<String>> {
        let user = actor.require(Permission::DeliveriesManage)?;
        if !self.mailer.available() {
            return Err(AppError::Conflict("e-mail is not configured".into()));
        }
        self.rate_limiter
            .hit(&format!("mailtest:{user}"), policy::CONFIRMATIONS_PER_USER)?;
        let account = repos::users::find_by_id(&self.db, user)
            .await?
            .ok_or(AppError::NotFound("user"))?;
        let email = Email::new(
            account.email.clone(),
            "Teste de envio do Mangytoons",
            "O servidor de e-mail está funcionando.".into(),
        );
        Ok(self
            .mailer
            .send(email)
            .await
            .err()
            .map(|e| clean_error(&e, &account.email)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digest_closes_at_eight_in_brasilia() {
        let at = |s: &str| s.parse::<DateTime<Utc>>().unwrap();
        let close = at("2026-12-22T11:00:00Z");
        assert_eq!(digest_cutoff(at("2026-12-22T11:00:00Z")), close);
        assert_eq!(digest_cutoff(at("2026-12-23T10:59:59Z")), close);
        assert_eq!(digest_cutoff(at("2026-12-22T23:00:00Z")), close);
    }

    #[test]
    fn errors_have_no_address() {
        let e = clean_error("550 <ana@example.com> unknown", "ana@example.com");
        assert_eq!(e, "550 <<endereço>> unknown");
    }
}
