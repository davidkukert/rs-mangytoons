//! Donations with Pix, on a page of LivePix that opens inside the site. They
//! give nothing in return, so nothing about them is kept here.

use std::{collections::HashMap, sync::Mutex, time::Duration};

use chrono::{DateTime, Utc};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::json;
use uuid::Uuid;

/// A donation waiting for the payment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Donation {
    /// What the provider calls it.
    pub reference: String,
    /// The page to pay, made to open inside other sites.
    pub url: String,
}

#[async_trait::async_trait]
pub trait Donations: Send + Sync {
    /// Whether there is a provider at all.
    fn available(&self) -> bool {
        true
    }
    /// Donations are pretended: no money moves.
    fn pretends(&self) -> bool {
        false
    }
    async fn start(&self, amount_cents: i32) -> Result<Donation, String>;
    async fn is_paid(&self, reference: &str) -> Result<bool, String>;
}

/// No donations in this site.
pub struct NoDonations;

#[async_trait::async_trait]
impl Donations for NoDonations {
    fn available(&self) -> bool {
        false
    }
    async fn start(&self, _: i32) -> Result<Donation, String> {
        Err("donations are off".into())
    }
    async fn is_paid(&self, _: &str) -> Result<bool, String> {
        Ok(false)
    }
}

/// Theirs are hexadecimal; ours, when pretending, are UUIDs.
fn is_reference(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

// ----- LivePix -----------------------------------------------------------------

const API: &str = "https://api.livepix.gg/v2";
const TOKEN: &str = "https://oauth.livepix.gg/oauth2/token";
/// The only place a person may be sent to pay; the reader's policy
/// (`deploy/web/entrypoint.sh`) opens nothing else either.
const CHECKOUT: &str = "https://checkout.livepix.gg/";

pub struct LivePix {
    http: reqwest::Client,
    client_id: String,
    client_secret: String,
    /// Where their page goes after the payment, inside the same frame.
    done_url: String,
    token: tokio::sync::Mutex<Option<(String, DateTime<Utc>)>>,
}

#[derive(Deserialize)]
struct Token {
    access_token: String,
    expires_in: Option<i64>,
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Started {
    reference: String,
    redirect_url: String,
}

#[derive(Deserialize)]
struct Received {
    reference: Option<String>,
}

fn read<T: DeserializeOwned>(body: &[u8]) -> Result<T, String> {
    serde_json::from_slice(body).map_err(|e| format!("livepix: {e}"))
}

fn checked(s: Started) -> Result<Donation, String> {
    // the person sees that page inside ours
    if !s.redirect_url.starts_with(CHECKOUT) || !is_reference(&s.reference) {
        return Err("livepix: unexpected answer".into());
    }
    Ok(Donation {
        reference: s.reference,
        url: s.redirect_url,
    })
}

impl LivePix {
    pub fn new(client_id: &str, client_secret: &str, done_url: String) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            http,
            client_id: client_id.into(),
            client_secret: client_secret.into(),
            done_url,
            token: tokio::sync::Mutex::new(None),
        })
    }

    async fn send(req: reqwest::RequestBuilder) -> Result<(reqwest::StatusCode, Vec<u8>), String> {
        let failed = |e: reqwest::Error| format!("livepix: {}", e.without_url());
        let res = req.send().await.map_err(failed)?;
        let status = res.status();
        Ok((status, res.bytes().await.map_err(failed)?.to_vec()))
    }

    /// Good for some time; whoever comes meanwhile waits for the same one.
    async fn token(&self) -> Result<String, String> {
        let mut kept = self.token.lock().await;
        if let Some((token, until)) = &*kept {
            if *until > Utc::now() {
                return Ok(token.clone());
            }
        }
        let form = [
            ("grant_type", "client_credentials"),
            ("client_id", &self.client_id),
            ("client_secret", &self.client_secret),
            ("scope", "payments:write payments:read"),
        ];
        let (status, body) = Self::send(self.http.post(TOKEN).form(&form)).await?;
        if !status.is_success() {
            // the body may repeat what was sent
            return Err(format!("livepix: {status} for the token"));
        }
        let t: Token = read(&body)?;
        let secs = t.expires_in.unwrap_or(3600) - 60;
        *kept = Some((
            t.access_token.clone(),
            Utc::now() + chrono::Duration::seconds(secs),
        ));
        Ok(t.access_token)
    }

    /// Once more with a new token when the kept one is refused.
    async fn call(&self, req: reqwest::RequestBuilder) -> Result<Vec<u8>, String> {
        let again = req.try_clone();
        let (mut status, mut body) = Self::send(req.bearer_auth(self.token().await?)).await?;
        if let (reqwest::StatusCode::UNAUTHORIZED, Some(req)) = (status, again) {
            *self.token.lock().await = None;
            (status, body) = Self::send(req.bearer_auth(self.token().await?)).await?;
        }
        if !status.is_success() {
            let text: String = String::from_utf8_lossy(&body).chars().take(200).collect();
            return Err(format!("livepix: {status} {text}"));
        }
        Ok(body)
    }
}

#[async_trait::async_trait]
impl Donations for LivePix {
    async fn start(&self, amount_cents: i32) -> Result<Donation, String> {
        let body =
            json!({ "amount": amount_cents, "currency": "BRL", "redirectUrl": self.done_url });
        let req = self
            .http
            .post(format!("{API}/payments"))
            .header("content-type", "application/json")
            .body(body.to_string());
        checked(read::<Data<Started>>(&self.call(req).await?)?.data)
    }

    /// Their list only has what was received.
    async fn is_paid(&self, reference: &str) -> Result<bool, String> {
        if !is_reference(reference) {
            return Ok(false);
        }
        let url = format!("{API}/payments?reference={reference}");
        let found: Data<Vec<Received>> = read(&self.call(self.http.get(url)).await?)?;
        Ok(found
            .data
            .iter()
            .any(|p| p.reference.as_deref() == Some(reference)))
    }
}

// ----- pretended ------------------------------------------------------------------

/// Donations that only exist in memory, for tests and development.
#[derive(Default)]
pub struct PretendDonations {
    /// The address of this API, which has the pretended page.
    base: String,
    /// Amount and whether it was paid.
    all: Mutex<HashMap<String, (i32, bool)>>,
}

impl PretendDonations {
    pub fn at(base: &str) -> Self {
        Self {
            base: base.trim_end_matches('/').into(),
            ..Self::default()
        }
    }
    pub fn amount(&self, reference: &str) -> Option<i32> {
        Some(self.all.lock().ok()?.get(reference)?.0)
    }
    /// Whether there was such a donation.
    pub fn pay(&self, reference: &str) -> bool {
        match self.all.lock() {
            Ok(mut all) => all.get_mut(reference).map(|d| d.1 = true).is_some(),
            Err(_) => false,
        }
    }
}

#[async_trait::async_trait]
impl Donations for PretendDonations {
    fn pretends(&self) -> bool {
        true
    }
    async fn start(&self, amount_cents: i32) -> Result<Donation, String> {
        let reference = Uuid::now_v7().to_string();
        let mut all = self.all.lock().map_err(|e| e.to_string())?;
        all.insert(reference.clone(), (amount_cents, false));
        Ok(Donation {
            url: format!("{}/donations/pretend?reference={reference}", self.base),
            reference,
        })
    }
    async fn is_paid(&self, reference: &str) -> Result<bool, String> {
        let all = self.all.lock().map_err(|e| e.to_string())?;
        Ok(all.get(reference).is_some_and(|d| d.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_their_page_to_pay() {
        let answer = |url: &str, reference: &str| {
            let body = json!({ "data": { "reference": reference, "redirectUrl": url } });
            checked(
                read::<Data<Started>>(body.to_string().as_bytes())
                    .unwrap()
                    .data,
            )
        };
        let id = "61021c7bdabe5e001225b65b";
        let page = format!("https://checkout.livepix.gg/{id}");
        assert_eq!(
            answer(&page, id).unwrap(),
            Donation {
                reference: id.into(),
                url: page.clone()
            }
        );
        for url in [
            "https://checkout.livepix.gg.example.com/x",
            "http://checkout.livepix.gg/x",
            "javascript:alert(1)",
        ] {
            assert!(answer(url, id).is_err());
        }
        assert!(answer(&page, "a&reference=b").is_err());
    }

    #[test]
    fn only_what_was_received() {
        let paid: Data<Vec<Received>> =
            read(br#"{"data":[{"id":"1","reference":"abc","amount":1000,"currency":"BRL"}]}"#)
                .unwrap();
        assert_eq!(paid.data[0].reference.as_deref(), Some("abc"));
        assert!(read::<Data<Vec<Received>>>(br#"{"data":[]}"#)
            .unwrap()
            .data
            .is_empty());
    }
}
