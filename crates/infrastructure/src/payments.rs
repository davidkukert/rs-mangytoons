//! Payments on the page of a provider. Nothing about cards or bank accounts
//! passes through here.

use std::{collections::HashMap, sync::Mutex, time::Duration};

use chrono::{DateTime, SecondsFormat, Utc};
use ring::hmac;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

/// What the page of the provider charges.
#[derive(Debug, Clone)]
pub struct Checkout {
    pub order_id: Uuid,
    pub title: String,
    pub amount_cents: i32,
    pub expires_at: DateTime<Utc>,
    /// Page of the reader where the person ends.
    pub back_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaymentState {
    Approved,
    /// The money went back, by us or by a dispute.
    Returned,
    /// Waiting, refused or given up.
    Other,
}

/// A payment as the provider sees it now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    pub reference: String,
    pub order_id: Option<Uuid>,
    pub state: PaymentState,
    pub amount_cents: i32,
}

#[async_trait::async_trait]
pub trait Payments: Send + Sync {
    /// Whether there is a provider at all.
    fn available(&self) -> bool {
        true
    }
    /// Payments are pretended: no money moves.
    fn pretends(&self) -> bool {
        false
    }
    /// Read from a public network, on a page of ours. The money goes straight
    /// to a wallet, and only its owner can send it back.
    fn chain(&self) -> Option<&dyn crate::chain::Chain> {
        None
    }
    /// The address of the page to pay.
    async fn checkout(&self, c: &Checkout) -> Result<String, String>;
    async fn find(&self, reference: &str) -> Result<Option<Payment>, String>;
    async fn of_order(&self, order: Uuid) -> Result<Vec<Payment>, String>;
    /// Gives the whole amount back. Repeating it doesn't pay twice.
    async fn refund(&self, reference: &str) -> Result<(), String>;
    /// Whether a notice (`data.id`, `x-request-id`, `x-signature`) is theirs.
    fn is_authentic(&self, id: &str, request_id: &str, signature: &str) -> bool;
}

/// No payments in this site.
pub struct NoPayments;

#[async_trait::async_trait]
impl Payments for NoPayments {
    fn available(&self) -> bool {
        false
    }
    async fn checkout(&self, _: &Checkout) -> Result<String, String> {
        Err("payments are off".into())
    }
    async fn find(&self, _: &str) -> Result<Option<Payment>, String> {
        Ok(None)
    }
    async fn of_order(&self, _: Uuid) -> Result<Vec<Payment>, String> {
        Ok(Vec::new())
    }
    async fn refund(&self, _: &str) -> Result<(), String> {
        Err("payments are off".into())
    }
    fn is_authentic(&self, _: &str, _: &str, _: &str) -> bool {
        false
    }
}

// ----- Mercado Pago ------------------------------------------------------------

const MERCADO_PAGO: &str = "https://api.mercadopago.com";
/// Everything but Pix. The balance of a Mercado Pago account can't be left out.
const NOT_PIX: [&str; 5] = ["credit_card", "debit_card", "prepaid_card", "ticket", "atm"];

pub struct MercadoPago {
    http: reqwest::Client,
    token: String,
    secret: hmac::Key,
    /// Where they tell that something changed, e.g. `https://api…/payments/notice`.
    notice_url: Option<String>,
}

#[derive(Deserialize)]
struct MpPayment {
    id: i64,
    status: String,
    external_reference: Option<String>,
    transaction_amount: f64,
    currency_id: Option<String>,
}

#[derive(Deserialize)]
struct MpSearch {
    results: Vec<MpPayment>,
}

#[derive(Deserialize)]
struct MpPreference {
    init_point: String,
}

impl From<MpPayment> for Payment {
    fn from(p: MpPayment) -> Self {
        let real = p.currency_id.as_deref() == Some("BRL");
        Self {
            reference: p.id.to_string(),
            order_id: p.external_reference.and_then(|r| r.parse().ok()),
            state: match p.status.as_str() {
                "approved" if real => PaymentState::Approved,
                "refunded" | "charged_back" => PaymentState::Returned,
                _ => PaymentState::Other,
            },
            amount_cents: (p.transaction_amount * 100.0).round() as i32,
        }
    }
}

impl MercadoPago {
    pub fn new(token: &str, secret: &str, notice_url: Option<String>) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            http,
            token: token.into(),
            secret: hmac::Key::new(hmac::HMAC_SHA256, secret.as_bytes()),
            notice_url,
        })
    }

    /// The body of the answer; `None` for 404. Errors never have the token.
    async fn call(&self, req: reqwest::RequestBuilder) -> Result<Option<Vec<u8>>, String> {
        let res = req
            .bearer_auth(&self.token)
            .send()
            .await
            .map_err(|e| format!("mercado pago: {}", e.without_url()))?;
        let status = res.status();
        if status == reqwest::StatusCode::NOT_FOUND {
            return Ok(None);
        }
        let body = res
            .bytes()
            .await
            .map_err(|e| format!("mercado pago: {}", e.without_url()))?;
        if !status.is_success() {
            let text: String = String::from_utf8_lossy(&body).chars().take(200).collect();
            return Err(format!("mercado pago: {status} {text}"));
        }
        Ok(Some(body.to_vec()))
    }
}

fn read<T: serde::de::DeserializeOwned>(body: &[u8]) -> Result<T, String> {
    serde_json::from_slice(body).map_err(|e| format!("mercado pago: {e}"))
}

fn is_reference(s: &str) -> bool {
    !s.is_empty() && s.len() <= 30 && s.bytes().all(|b| b.is_ascii_digit())
}

/// What Mercado Pago is asked for.
fn preference(c: &Checkout, notice_url: Option<&str>) -> serde_json::Value {
    let until = c.expires_at.to_rfc3339_opts(SecondsFormat::Millis, false);
    let mut p = json!({
        "items": [{
            "id": c.order_id,
            "title": c.title,
            "quantity": 1,
            "currency_id": "BRL",
            "unit_price": f64::from(c.amount_cents) / 100.0,
        }],
        "external_reference": c.order_id,
        "payment_methods": {
            "excluded_payment_types": NOT_PIX.map(|id| json!({ "id": id })),
        },
        "expires": true,
        "expiration_date_to": until,
    });
    // they only take https
    if c.back_url.starts_with("https://") {
        p["back_urls"] =
            json!({ "success": c.back_url, "pending": c.back_url, "failure": c.back_url });
    }
    if let Some(url) = notice_url {
        p["notification_url"] = json!(url);
    }
    p
}

#[async_trait::async_trait]
impl Payments for MercadoPago {
    async fn checkout(&self, c: &Checkout) -> Result<String, String> {
        let body = preference(c, self.notice_url.as_deref()).to_string();
        let req = self
            .http
            .post(format!("{MERCADO_PAGO}/checkout/preferences"))
            .header("content-type", "application/json")
            .header("x-idempotency-key", c.order_id.to_string())
            .body(body);
        let body = self.call(req).await?.ok_or("mercado pago: 404")?;
        let p: MpPreference = read(&body)?;
        // the person is sent there
        if !p.init_point.starts_with("https://") {
            return Err("mercado pago: unexpected address".into());
        }
        Ok(p.init_point)
    }

    async fn find(&self, reference: &str) -> Result<Option<Payment>, String> {
        if !is_reference(reference) {
            return Ok(None);
        }
        let url = format!("{MERCADO_PAGO}/v1/payments/{reference}");
        match self.call(self.http.get(url)).await? {
            Some(body) => Ok(Some(read::<MpPayment>(&body)?.into())),
            None => Ok(None),
        }
    }

    async fn of_order(&self, order: Uuid) -> Result<Vec<Payment>, String> {
        let url = format!("{MERCADO_PAGO}/v1/payments/search?external_reference={order}");
        match self.call(self.http.get(url)).await? {
            Some(body) => {
                let found: MpSearch = read(&body)?;
                Ok(found.results.into_iter().map(Into::into).collect())
            }
            None => Ok(Vec::new()),
        }
    }

    async fn refund(&self, reference: &str) -> Result<(), String> {
        if !is_reference(reference) {
            return Err("not a payment".into());
        }
        let req = self
            .http
            .post(format!("{MERCADO_PAGO}/v1/payments/{reference}/refunds"))
            .header("content-type", "application/json")
            .header("x-idempotency-key", format!("refund-{reference}"))
            .body("{}");
        self.call(req)
            .await?
            .map(|_| ())
            .ok_or_else(|| "mercado pago: 404".into())
    }

    fn is_authentic(&self, id: &str, request_id: &str, signature: &str) -> bool {
        let part = |name: &str| {
            signature
                .split(',')
                .filter_map(|p| p.trim().split_once('='))
                .find(|(k, _)| *k == name)
                .map(|(_, v)| v)
        };
        let (Some(ts), Some(v1)) = (part("ts"), part("v1").and_then(unhex)) else {
            return false;
        };
        let signed = format!(
            "id:{};request-id:{request_id};ts:{ts};",
            id.to_ascii_lowercase()
        );
        hmac::verify(&self.secret, signed.as_bytes(), &v1).is_ok()
    }
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.is_ascii() || !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

// ----- pretended ------------------------------------------------------------------

/// Payments that only exist in memory, for tests and development.
#[derive(Default)]
pub struct PretendPayments {
    /// Where the pretended page is (development).
    page: String,
    checkouts: Mutex<HashMap<Uuid, Checkout>>,
    payments: Mutex<Vec<Payment>>,
    refunds: Mutex<Vec<String>>,
    fail: Mutex<bool>,
}

impl PretendPayments {
    pub fn at(page: &str) -> Self {
        Self {
            page: page.into(),
            ..Self::default()
        }
    }
    /// Pays an order; `amount` when it isn't the one asked. Returns where the
    /// person goes next.
    pub fn pay(&self, order: Uuid, amount: Option<i32>) -> Option<String> {
        let c = self.checkouts.lock().ok()?.get(&order)?.clone();
        self.payments.lock().ok()?.push(Payment {
            // unique across restarts: the database remembers them
            reference: format!("pretend-{}", Uuid::now_v7()),
            order_id: Some(order),
            state: PaymentState::Approved,
            amount_cents: amount.unwrap_or(c.amount_cents),
        });
        Some(c.back_url)
    }
    /// A dispute gave the money back.
    pub fn take_back(&self, order: Uuid) {
        if let Ok(mut all) = self.payments.lock() {
            all.iter_mut()
                .filter(|p| p.order_id == Some(order))
                .for_each(|p| p.state = PaymentState::Returned);
        }
    }
    pub fn refunds(&self) -> Vec<String> {
        self.refunds.lock().map(|r| r.clone()).unwrap_or_default()
    }
    pub fn checkouts(&self) -> usize {
        self.checkouts.lock().map(|c| c.len()).unwrap_or_default()
    }
    pub fn fail(&self, on: bool) {
        if let Ok(mut f) = self.fail.lock() {
            *f = on;
        }
    }
    fn up(&self) -> Result<(), String> {
        match self.fail.lock() {
            Ok(f) if !*f => Ok(()),
            _ => Err("the provider is down".into()),
        }
    }
}

#[async_trait::async_trait]
impl Payments for PretendPayments {
    fn pretends(&self) -> bool {
        true
    }
    async fn checkout(&self, c: &Checkout) -> Result<String, String> {
        self.up()?;
        self.checkouts
            .lock()
            .map_err(|e| e.to_string())?
            .insert(c.order_id, c.clone());
        Ok(format!(
            "{}/payments/pretend?order={}",
            self.page, c.order_id
        ))
    }
    async fn find(&self, reference: &str) -> Result<Option<Payment>, String> {
        self.up()?;
        let all = self.payments.lock().map_err(|e| e.to_string())?;
        Ok(all.iter().find(|p| p.reference == reference).cloned())
    }
    async fn of_order(&self, order: Uuid) -> Result<Vec<Payment>, String> {
        self.up()?;
        let all = self.payments.lock().map_err(|e| e.to_string())?;
        Ok(all
            .iter()
            .filter(|p| p.order_id == Some(order))
            .cloned()
            .collect())
    }
    async fn refund(&self, reference: &str) -> Result<(), String> {
        self.up()?;
        let mut all = self.payments.lock().map_err(|e| e.to_string())?;
        // one of before a restart is fine too: no money moves
        if let Some(p) = all.iter_mut().find(|p| p.reference == reference) {
            p.state = PaymentState::Returned;
        }
        let mut done = self.refunds.lock().map_err(|e| e.to_string())?;
        if !done.iter().any(|r| r == reference) {
            done.push(reference.into());
        }
        Ok(())
    }
    fn is_authentic(&self, _: &str, _: &str, signature: &str) -> bool {
        signature == "pretend"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_signed_notices() {
        let mp = MercadoPago::new("t", "segredo", None).unwrap();
        let signed = |text: &str| {
            let tag = hmac::sign(
                &hmac::Key::new(hmac::HMAC_SHA256, b"segredo"),
                text.as_bytes(),
            );
            let hex: String = tag.as_ref().iter().map(|b| format!("{b:02x}")).collect();
            format!("ts=1742505638683,v1={hex}")
        };
        let good = signed("id:123456;request-id:abc;ts:1742505638683;");
        assert!(mp.is_authentic("123456", "abc", &good));
        assert!(!mp.is_authentic("123457", "abc", &good));
        assert!(!mp.is_authentic("123456", "abd", &good));
        for bad in ["", "ts=1,v1=", "v1=00", "ts=1,v1=zz", "ts=1,v1=é0"] {
            assert!(!mp.is_authentic("123456", "abc", bad), "{bad}");
        }
    }

    #[test]
    fn asks_only_for_pix() {
        let c = Checkout {
            order_id: Uuid::nil(),
            title: "30 dias".into(),
            amount_cents: 990,
            expires_at: "2026-12-23T10:00:00Z".parse().unwrap(),
            back_url: "http://localhost/x".into(),
        };
        let p = preference(&c, None);
        assert_eq!(p["items"][0]["unit_price"], 9.9);
        assert_eq!(p["expiration_date_to"], "2026-12-23T10:00:00.000+00:00");
        assert_eq!(
            p["payment_methods"]["excluded_payment_types"][0]["id"],
            "credit_card"
        );
        assert!(p.get("back_urls").is_none() && p.get("notification_url").is_none());
    }

    #[test]
    fn reads_payments() {
        let of = |status: &str, currency: &str| {
            let p: MpPayment = read(
                json!({ "id": 7, "status": status, "external_reference": Uuid::nil(),
                    "transaction_amount": 9.9, "currency_id": currency, "extra": 1 })
                .to_string()
                .as_bytes(),
            )
            .unwrap();
            Payment::from(p)
        };
        let p = of("approved", "BRL");
        assert_eq!((p.reference.as_str(), p.amount_cents), ("7", 990));
        assert_eq!(
            (p.order_id, p.state),
            (Some(Uuid::nil()), PaymentState::Approved)
        );
        assert_eq!(of("approved", "ARS").state, PaymentState::Other);
        assert_eq!(of("pending", "BRL").state, PaymentState::Other);
        assert_eq!(of("charged_back", "BRL").state, PaymentState::Returned);
    }
}
