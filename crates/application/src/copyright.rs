//! Copyright: requests to take content down, sent without an account, and
//! what the team decides about them.

use chrono::{Duration, Utc};
use domain::{
    copyright::{
        chapter_ranges, Claim, ClaimRole, ClaimStatus, ANSWER_DAYS, CONFIRM_DAYS, MAX_TEXT,
    },
    notification::NotificationKind,
    validation::{normalize_email, validate_email, validate_len},
    Permission,
};
use infrastructure::{
    crypto,
    mailer::Email,
    repos::{self, copyright::NewClaim},
};
use serde_json::json;
use uuid::Uuid;

use crate::{
    audit,
    auth::ip_key,
    pagination::{encode_cursor, Page, PageRequest, TimeCursor},
    rate_limit::policy,
    Actor, App, AppError, AppResult,
};

const TOKEN_PREFIX: &str = "mtd";
const UNLOCK_NOTE: &str = "Retirado por direitos autorais";

pub struct ClaimInput {
    pub claimant: String,
    pub email: String,
    pub role: ClaimRole,
    pub holder: String,
    pub work_slug: String,
    /// `1, 3-5`; empty for the whole work.
    pub chapters: String,
    pub proof: String,
    /// Under the law, what the request says is true.
    pub declares: bool,
}

/// What a group reads when something of theirs goes off the air.
const TAKEN_DOWN: &str =
    "Não envie de novo. Se o grupo tem autorização, mande as provas para o contato do site.";

impl App {
    /// Keeps the request and sends the link that confirms the e-mail. Only
    /// then the team sees it.
    pub async fn claim_copyright(&self, actor: &Actor, input: ClaimInput) -> AppResult<()> {
        let claimant = input.claimant.trim();
        validate_len("claimant", claimant, 3, 200)?;
        let email = normalize_email(&input.email);
        validate_email(&email)?;
        let holder = match input.role {
            ClaimRole::Holder => "",
            ClaimRole::Representative => input.holder.trim(),
        };
        if input.role == ClaimRole::Representative {
            validate_len("holder", holder, 2, 200)?;
        }
        let proof = input.proof.trim();
        validate_len("proof", proof, 20, MAX_TEXT)?;
        if !input.declares {
            return Err(AppError::validation("declares", "must be accepted"));
        }
        if !self.mailer.available() {
            return Err(AppError::Conflict("this site cannot send e-mails".into()));
        }
        let (work_id, work_title) = repos::copyright::public_work(&self.db, input.work_slug.trim())
            .await?
            .ok_or(AppError::NotFound("work"))?;
        let chapters = input.chapters.trim();
        validate_len("chapters", chapters, 0, 500)?;
        let mut chapter_ids = vec![];
        if !chapters.is_empty() {
            let ranges = chapter_ranges(chapters)
                .ok_or_else(|| AppError::validation("chapters", "write them like 1, 3-5"))?;
            for range in ranges {
                let found = repos::copyright::chapters_between(&self.db, work_id, range).await?;
                if found.is_empty() {
                    return Err(AppError::validation("chapters", "no such chapter"));
                }
                chapter_ids.extend(found);
            }
            chapter_ids.sort_unstable();
            chapter_ids.dedup();
        }
        // only what is worth an e-mail counts
        self.rate_limiter.hit(
            &format!("claim:ip:{}", ip_key(actor)),
            policy::CLAIMS_PER_IP,
        )?;
        self.rate_limiter
            .hit(&format!("claim:mail:{email}"), policy::CLAIMS_PER_EMAIL)?;

        let token = crypto::generate_token(TOKEN_PREFIX);
        let id = domain::new_id();
        repos::copyright::insert(
            &self.db,
            &NewClaim {
                id,
                claimant,
                email: &email,
                role: input.role,
                holder,
                work_id,
                work_title: &work_title,
                chapter_ids: &chapter_ids,
                chapters,
                proof,
                token_hash: &crypto::token_hash(&token),
            },
        )
        .await?;
        let link = self.reader_url(&format!("/direitos-autorais#confirmar={token}"));
        // nothing the person wrote goes in: anyone can type any address
        let body = format!(
            "Olá!\n\nAlguém usou este endereço para pedir a retirada de um conteúdo por direitos \
             autorais. Se foi você, confirme o pedido no link abaixo (válido por {CONFIRM_DAYS} \
             dias):\n\n{link}\n\nSe não foi, ignore esta mensagem: sem a confirmação, nada \
             acontece e os dados são apagados."
        );
        let mail = Email::new(email, "Confirme seu pedido de direitos autorais", body);
        if let Err(e) = self.mailer.send(mail).await {
            tracing::error!(error = %e, "failed to send the confirmation of a copyright claim");
            repos::copyright::delete(&self.db, id).await?;
            return Err(AppError::Conflict(
                "the confirmation e-mail could not be sent".into(),
            ));
        }
        Ok(())
    }

    /// `None`: the link is old or was used.
    pub async fn confirm_copyright_claim(
        &self,
        actor: &Actor,
        token: &str,
    ) -> AppResult<Option<Claim>> {
        self.rate_limiter.hit(
            &format!("claim-confirm:{}", ip_key(actor)),
            policy::RESET_CONFIRM_PER_IP,
        )?;
        let now = Utc::now();
        let claim = repos::copyright::confirm(
            &self.db,
            &crypto::token_hash(token),
            now - Duration::days(CONFIRM_DAYS),
            now + Duration::days(ANSWER_DAYS),
        )
        .await?;
        if let Some(c) = &claim {
            let subject = format!("Novo pedido de direitos autorais nº {}", c.number);
            let body = format!(
                "Chegou o pedido nº {} sobre “{}”. Responda em até {ANSWER_DAYS} dias, em \
                 “Direitos autorais”, no painel.",
                c.number, c.work_title
            );
            for to in repos::copyright::deciders(&self.db).await? {
                if let Err(e) = self
                    .mailer
                    .send(Email::new(to, &subject, body.clone()))
                    .await
                {
                    tracing::error!(error = %e, "failed to tell the team about a copyright claim");
                }
            }
        }
        Ok(claim)
    }

    pub(crate) async fn forget_unconfirmed_claims(&self) -> AppResult<()> {
        let before = Utc::now() - Duration::days(CONFIRM_DAYS);
        repos::copyright::forget_unconfirmed(&self.db, before).await?;
        Ok(())
    }

    // ----- the team ---------------------------------------------------------------

    /// In one state or, without it, what waits for a decision.
    pub async fn copyright_claims(
        &self,
        actor: &Actor,
        status: Option<ClaimStatus>,
        page: PageRequest,
    ) -> AppResult<Page<Claim>> {
        actor.require(Permission::CopyrightManage)?;
        let size = page.size()?;
        let after = page.cursor::<TimeCursor>()?.map(|c| (c.0, c.1));
        let (rows, total) = tokio::try_join!(
            repos::copyright::list(&self.db, status, after, size + 1),
            repos::copyright::count(&self.db, status),
        )?;
        Ok(Page::from_rows(
            rows,
            size,
            total,
            |c| encode_cursor(&TimeCursor(c.created_at, c.id)),
            |c| c,
        ))
    }

    pub async fn waiting_claim_count(&self, actor: &Actor) -> AppResult<i64> {
        actor.require(Permission::CopyrightManage)?;
        Ok(repos::copyright::count(&self.db, None).await?)
    }

    /// Takes the content down or refuses the request. A refused one can still
    /// be accepted later.
    pub async fn decide_copyright_claim(
        &self,
        actor: &Actor,
        id: Uuid,
        take_down: bool,
        answer: &str,
    ) -> AppResult<Claim> {
        actor.require(Permission::CopyrightManage)?;
        let answer = answer.trim();
        validate_len("answer", answer, if take_down { 0 } else { 10 }, MAX_TEXT)?;
        let mut tx = self.db.begin().await?;
        let before = repos::copyright::lock(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound("claim"))?;
        let possible = match before.status {
            ClaimStatus::Open => true,
            ClaimStatus::Rejected => take_down,
            _ => false,
        };
        if !possible {
            return Err(AppError::Conflict("someone already decided this".into()));
        }
        let status = match take_down {
            true => ClaimStatus::Upheld,
            false => ClaimStatus::Rejected,
        };
        let claim =
            repos::copyright::decide(&mut *tx, id, status, answer, actor.user_id, false).await?;
        let mut coins_returned = 0;
        if take_down {
            let chapters = repos::copyright::take_down(&mut tx, &claim).await?;
            coins_returned =
                repos::coins::return_unlocks(&mut *tx, &chapters, true, UNLOCK_NOTE).await?;
            // without who asked for it: the notice only says what went down
            let subject = match claim.chapters.as_str() {
                "" => claim.work_title.clone(),
                list => format!("{} · {list}", claim.work_title),
            };
            for group in repos::groups::strike(&mut tx, claim.id, &chapters).await? {
                let people = repos::groups::to_warn(&mut *tx, group, None).await?;
                let kind = NotificationKind::GroupTakenDown;
                repos::groups::notify(&mut *tx, &people, Some(group), kind, &subject, TAKEN_DOWN)
                    .await?;
            }
            if let Some(work) = claim.work_id {
                repos::content::refresh_work_last_chapter(&mut *tx, work).await?;
            }
        }
        let action = match take_down {
            true => "copyright.taken_down",
            false => "copyright.rejected",
        };
        let changes = json!({ "number": claim.number, "work": claim.work_title, "workId": claim.work_id,
            "chapters": claim.chapters, "answer": answer, "coinsReturnedTo": coins_returned });
        audit::record(
            &mut *tx,
            actor,
            action,
            "copyright_claim",
            Some(id),
            changes,
        )
        .await?;
        tx.commit().await?;
        self.send_claim_answer(claim).await
    }

    /// Answers who contested: the content comes back, or stays down for good.
    /// Bringing it back also works without a contest, to undo a mistake.
    pub async fn settle_copyright_claim(
        &self,
        actor: &Actor,
        id: Uuid,
        bring_back: bool,
        answer: &str,
    ) -> AppResult<Claim> {
        actor.require(Permission::CopyrightManage)?;
        let answer = answer.trim();
        validate_len("answer", answer, 10, MAX_TEXT)?;
        let mut tx = self.db.begin().await?;
        let before = repos::copyright::lock(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound("claim"))?;
        if before.status != ClaimStatus::Upheld || !(bring_back || before.is_contested()) {
            return Err(AppError::Conflict("someone already decided this".into()));
        }
        let status = match bring_back {
            true => ClaimStatus::Restored,
            false => ClaimStatus::Upheld,
        };
        let claim =
            repos::copyright::decide(&mut *tx, id, status, answer, actor.user_id, true).await?;
        if bring_back {
            repos::copyright::bring_back(&mut tx, &claim).await?;
            repos::groups::forgive(&mut *tx, claim.id).await?;
            if let Some(work) = claim.work_id {
                repos::content::refresh_work_last_chapter(&mut *tx, work).await?;
            }
        }
        let action = match bring_back {
            true => "copyright.restored",
            false => "copyright.kept_down",
        };
        let changes = json!({ "number": claim.number, "work": claim.work_title,
            "workId": claim.work_id, "chapters": claim.chapters, "answer": answer });
        audit::record(
            &mut *tx,
            actor,
            action,
            "copyright_claim",
            Some(id),
            changes,
        )
        .await?;
        tx.commit().await?;
        self.send_claim_answer(claim).await
    }

    /// Tries the e-mail of the last answer again.
    pub async fn resend_claim_answer(&self, actor: &Actor, id: Uuid) -> AppResult<Claim> {
        actor.require(Permission::CopyrightManage)?;
        let claim = repos::copyright::find(&self.db, id)
            .await?
            .ok_or(AppError::NotFound("claim"))?;
        if claim.decided_at.is_none() || claim.answered_at.is_some() {
            return Err(AppError::Conflict("there is no answer to send".into()));
        }
        self.send_claim_answer(claim).await
    }

    /// A failure is not an error: the decision stands, and `answered_at` stays
    /// empty for the panel to offer it again.
    async fn send_claim_answer(&self, claim: Claim) -> AppResult<Claim> {
        let what = match claim.chapters.as_str() {
            "" => format!("“{}”", claim.work_title),
            c if c.contains([',', ';', '-', '\n']) => {
                format!("“{}” (capítulos {c})", claim.work_title)
            }
            c => format!("“{}” (capítulo {c})", claim.work_title),
        };
        let result = match (claim.status, claim.settled_at) {
            (ClaimStatus::Rejected, _) => format!("Não vamos retirar do ar {what}."),
            (ClaimStatus::Restored, _) => {
                format!("Depois de uma nova análise, {what} volta ao ar.")
            }
            (_, None) => format!("Retiramos do ar {what}."),
            (_, Some(_)) => {
                format!("Quem publicou contestou, e decidimos manter fora do ar {what}.")
            }
        };
        let reason = match claim.answer.as_str() {
            "" => String::new(),
            a => format!("\n\n{a}"),
        };
        let body = format!(
            "Olá, {}!\n\nSobre seu pedido de direitos autorais nº {}:\n\n{result}{reason}\n\n\
             Para acrescentar algo, faça um novo pedido em {} e cite este número.",
            claim.claimant,
            claim.number,
            self.reader_url("/direitos-autorais"),
        );
        let subject = format!("Seu pedido de direitos autorais nº {}", claim.number);
        match self
            .mailer
            .send(Email::new(claim.email.clone(), &subject, body))
            .await
        {
            Ok(()) => Ok(repos::copyright::set_answered(&self.db, claim.id).await?),
            Err(e) => {
                tracing::error!(error = %e, "failed to send the answer of a copyright claim");
                Ok(claim)
            }
        }
    }

    // ----- who publishes ----------------------------------------------------------

    /// What keeps a work, or chapters of it, down.
    pub async fn takedowns(&self, actor: &Actor, work: Uuid) -> AppResult<Vec<Claim>> {
        require_publisher(actor)?;
        Ok(repos::copyright::upheld_for_work(&self.db, work).await?)
    }

    /// Once for each takedown.
    pub async fn contest_takedown(&self, actor: &Actor, id: Uuid, text: &str) -> AppResult<Claim> {
        let user = require_publisher(actor)?;
        let text = text.trim();
        validate_len("text", text, 20, MAX_TEXT)?;
        let mut tx = self.db.begin().await?;
        let before = repos::copyright::lock(&mut tx, id)
            .await?
            .ok_or(AppError::NotFound("claim"))?;
        if before.status != ClaimStatus::Upheld || before.contested_at.is_some() {
            return Err(AppError::Conflict("it was already contested".into()));
        }
        let claim = repos::copyright::contest(&mut *tx, id, text, user).await?;
        let changes = json!({ "number": claim.number, "work": claim.work_title, "text": text });
        audit::record(
            &mut *tx,
            actor,
            "copyright.contested",
            "copyright_claim",
            Some(id),
            changes,
        )
        .await?;
        tx.commit().await?;
        Ok(claim)
    }
}

fn require_publisher(actor: &Actor) -> AppResult<Uuid> {
    if actor.permissions.contains(&Permission::WorksManage) {
        actor.require(Permission::WorksManage)
    } else {
        actor.require(Permission::ChaptersManage)
    }
}
