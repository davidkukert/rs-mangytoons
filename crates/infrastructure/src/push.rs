//! Web Push: messages encrypted for one browser (RFC 8291) and signed with
//! the key of this site (VAPID, RFC 8292).

use std::sync::Mutex;

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ring::{
    aead, agreement, hkdf,
    rand::{SecureRandom, SystemRandom},
    signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING},
};

/// The push services of the browsers. The address comes from the browser of
/// the person, so nothing else is ever called.
const SERVICES: [&str; 4] = [
    "fcm.googleapis.com",
    "push.services.mozilla.com",
    "notify.windows.com",
    "push.apple.com",
];
/// How long the service keeps a message for a browser that is away.
const TTL_SECONDS: u32 = 24 * 3600;
const RECORD_SIZE: u32 = 4096;

/// Where to send: what the browser gives when it subscribes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushTarget {
    pub endpoint: String,
    pub p256dh: Vec<u8>,
    pub auth: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PushError {
    /// The browser does not take messages any more.
    Gone,
    /// Worth trying later.
    Temporary(String),
    Permanent(String),
}

#[async_trait::async_trait]
pub trait PushSender: Send + Sync {
    /// Browsers need it to subscribe. `None`: push is off in this site.
    fn public_key(&self) -> Option<String>;
    async fn send(&self, target: &PushTarget, payload: &[u8]) -> Result<(), PushError>;
}

/// Whether the address is of a known push service, over https.
pub fn is_push_service(endpoint: &str) -> bool {
    let Ok(url) = reqwest::Url::parse(endpoint) else {
        return false;
    };
    let host = url.host_str().unwrap_or_default();
    url.scheme() == "https"
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && SERVICES
            .iter()
            .any(|s| host == *s || host.strip_suffix(s).is_some_and(|h| h.ends_with('.')))
}

/// A new key for `PUSH_PRIVATE_KEY`.
pub fn generate_private_key() -> Result<String, String> {
    EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
        .map(|k| B64.encode(k))
        .map_err(|e| e.to_string())
}

struct Len(usize);

impl hkdf::KeyType for Len {
    fn len(&self) -> usize {
        self.0
    }
}

fn hkdf<const N: usize>(
    salt: &[u8],
    secret: &[u8],
    info: &[&[u8]],
) -> Result<[u8; N], ring::error::Unspecified> {
    let mut out = [0; N];
    hkdf::Salt::new(hkdf::HKDF_SHA256, salt)
        .extract(secret)
        .expand(info, Len(N))?
        .fill(&mut out)?;
    Ok(out)
}

/// The message as the browser reads it (`aes128gcm`, one record). `own` is
/// the public half of the key that made `shared`.
fn seal(
    target: &PushTarget,
    shared: &[u8],
    own: &[u8],
    salt: &[u8; 16],
    payload: &[u8],
) -> Result<Vec<u8>, ring::error::Unspecified> {
    let ikm: [u8; 32] = hkdf(
        &target.auth,
        shared,
        &[b"WebPush: info\0", &target.p256dh, own],
    )?;
    let key: [u8; 16] = hkdf(salt, &ikm, &[b"Content-Encoding: aes128gcm\0"])?;
    let nonce: [u8; 12] = hkdf(salt, &ikm, &[b"Content-Encoding: nonce\0"])?;
    let mut sealed = payload.to_vec();
    // last record, no padding
    sealed.push(2);
    aead::LessSafeKey::new(aead::UnboundKey::new(&aead::AES_128_GCM, &key)?)
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::empty(),
            &mut sealed,
        )?;
    let mut body = Vec::with_capacity(21 + own.len() + sealed.len());
    body.extend_from_slice(salt);
    body.extend_from_slice(&RECORD_SIZE.to_be_bytes());
    body.push(own.len() as u8);
    body.extend_from_slice(own);
    body.extend_from_slice(&sealed);
    Ok(body)
}

fn encrypt(target: &PushTarget, payload: &[u8]) -> Result<Vec<u8>, ring::error::Unspecified> {
    let random = SystemRandom::new();
    let mut salt = [0; 16];
    random.fill(&mut salt)?;
    let key = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &random)?;
    let own = key.compute_public_key()?;
    let theirs = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &target.p256dh);
    agreement::agree_ephemeral(key, &theirs, |shared| {
        seal(target, shared, own.as_ref(), &salt, payload)
    })?
}

/// Whether the keys given by a browser can be used.
pub fn is_valid_target(target: &PushTarget) -> bool {
    is_push_service(&target.endpoint)
        && target.auth.len() == 16
        && target.p256dh.len() == 65
        && encrypt(target, b"").is_ok()
}

/// Sends through the push services.
pub struct WebPush {
    key: EcdsaKeyPair,
    /// Who the services can talk to: a `mailto:` or `https:` address.
    contact: String,
    http: reqwest::Client,
}

impl WebPush {
    pub fn new(private_key: &str, contact: &str) -> Result<Self, String> {
        let der = B64
            .decode(private_key.trim())
            .map_err(|_| "PUSH_PRIVATE_KEY is not a key of `api generate-push-key`")?;
        let key =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &der, &SystemRandom::new())
                .map_err(|_| "PUSH_PRIVATE_KEY is not a key of `api generate-push-key`")?;
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| e.to_string())?;
        Ok(Self {
            key,
            contact: contact.into(),
            http,
        })
    }

    /// The `Authorization` for one service, for the next hours.
    fn authorization(&self, endpoint: &reqwest::Url) -> Result<String, String> {
        let expires = chrono::Utc::now().timestamp() + 12 * 3600;
        let claims = serde_json::json!({
            "aud": endpoint.origin().ascii_serialization(), "exp": expires, "sub": self.contact,
        });
        let text = format!(
            "{}.{}",
            B64.encode(r#"{"typ":"JWT","alg":"ES256"}"#),
            B64.encode(claims.to_string())
        );
        let signature = self
            .key
            .sign(&SystemRandom::new(), text.as_bytes())
            .map_err(|e| e.to_string())?;
        Ok(format!(
            "vapid t={text}.{}, k={}",
            B64.encode(signature),
            B64.encode(self.key.public_key())
        ))
    }
}

#[async_trait::async_trait]
impl PushSender for WebPush {
    fn public_key(&self) -> Option<String> {
        Some(B64.encode(self.key.public_key()))
    }

    async fn send(&self, target: &PushTarget, payload: &[u8]) -> Result<(), PushError> {
        if !is_push_service(&target.endpoint) {
            return Err(PushError::Gone);
        }
        let url = reqwest::Url::parse(&target.endpoint).map_err(|_| PushError::Gone)?;
        let body = encrypt(target, payload)
            .map_err(|_| PushError::Permanent("could not encrypt the message".into()))?;
        let authorization = self.authorization(&url).map_err(PushError::Permanent)?;
        let res = self
            .http
            .post(url)
            .header("Authorization", authorization)
            .header("Content-Encoding", "aes128gcm")
            .header("Content-Type", "application/octet-stream")
            .header("TTL", TTL_SECONDS)
            .header("Urgency", "normal")
            .body(body)
            .send()
            .await
            // the address identifies the browser: out of the message
            .map_err(|e| PushError::Temporary(format!("push service: {}", e.without_url())))?;
        let status = res.status();
        match status.as_u16() {
            200..=299 => Ok(()),
            404 | 410 => Err(PushError::Gone),
            408 | 429 | 500..=599 => Err(PushError::Temporary(format!("push service: {status}"))),
            _ => Err(PushError::Permanent(format!("push service: {status}"))),
        }
    }
}

/// Push is not configured.
pub struct NoPush;

#[async_trait::async_trait]
impl PushSender for NoPush {
    fn public_key(&self) -> Option<String> {
        None
    }
    async fn send(&self, _target: &PushTarget, _payload: &[u8]) -> Result<(), PushError> {
        Err(PushError::Permanent("push is not configured".into()))
    }
}

/// Keeps messages in memory and fails as told (tests).
#[derive(Default)]
pub struct MemoryPush {
    sent: Mutex<Vec<(String, serde_json::Value)>>,
    fail: Mutex<Option<PushError>>,
}

impl MemoryPush {
    /// `(endpoint, payload)`.
    pub fn sent(&self) -> Vec<(String, serde_json::Value)> {
        self.sent.lock().map(|v| v.clone()).unwrap_or_default()
    }
    pub fn fail_with(&self, error: Option<PushError>) {
        if let Ok(mut f) = self.fail.lock() {
            *f = error;
        }
    }
}

#[async_trait::async_trait]
impl PushSender for MemoryPush {
    fn public_key(&self) -> Option<String> {
        Some("test-key".into())
    }
    async fn send(&self, target: &PushTarget, payload: &[u8]) -> Result<(), PushError> {
        if let Some(e) = self.fail.lock().ok().and_then(|f| f.clone()) {
            return Err(e);
        }
        if let Ok(mut sent) = self.sent.lock() {
            let value = serde_json::from_slice(payload).unwrap_or_default();
            sent.push((target.endpoint.clone(), value));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(s: &str) -> Vec<u8> {
        B64.decode(s).unwrap()
    }

    /// The example of RFC 8291, section 5 and appendix A.
    #[test]
    fn encrypts_like_the_standard() {
        let target = PushTarget {
            endpoint: String::new(),
            p256dh: bytes("BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4"),
            auth: bytes("BTBZMqHH6r4Tts7J_aSIgg"),
        };
        let own = bytes("BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8");
        let shared = bytes("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs");
        let salt = bytes("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap();
        let body = seal(
            &target,
            &shared,
            &own,
            &salt,
            b"When I grow up, I want to be a watermelon",
        )
        .unwrap();
        assert_eq!(
            B64.encode(body),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
        assert!(encrypt(&target, b"x").is_ok());
    }

    #[test]
    fn signs_with_the_generated_key() {
        let push = WebPush::new(&generate_private_key().unwrap(), "mailto:a@example.com").unwrap();
        let url = reqwest::Url::parse("https://fcm.googleapis.com/fcm/send/abc").unwrap();
        let header = push.authorization(&url).unwrap();
        let (token, key) = header
            .strip_prefix("vapid t=")
            .unwrap()
            .split_once(", k=")
            .unwrap();
        assert_eq!(Some(key.to_string()), push.public_key());
        let (text, signature) = token.rsplit_once('.').unwrap();
        ring::signature::UnparsedPublicKey::new(
            &ring::signature::ECDSA_P256_SHA256_FIXED,
            bytes(key),
        )
        .verify(text.as_bytes(), &bytes(signature))
        .unwrap();
        let claims: serde_json::Value =
            serde_json::from_slice(&bytes(text.split_once('.').unwrap().1)).unwrap();
        assert_eq!(claims["aud"], "https://fcm.googleapis.com");
        assert!(WebPush::new("not a key", "").is_err());
    }

    #[test]
    fn only_calls_push_services() {
        for ok in [
            "https://fcm.googleapis.com/fcm/send/abc:def",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
            "https://web.push.apple.com/abc",
            "https://db5p.notify.windows.com/w/?token=abc",
        ] {
            assert!(is_push_service(ok), "{ok}");
        }
        for bad in [
            "http://fcm.googleapis.com/x",
            "https://fcm.googleapis.com:8443/x",
            "https://evilfcm.googleapis.com.example.com/x",
            "https://evil-push.apple.com/x",
            "https://user@fcm.googleapis.com/x",
            "https://127.0.0.1/x",
            "https://localhost/x",
            "file:///etc/passwd",
            "nothing",
        ] {
            assert!(!is_push_service(bad), "{bad}");
        }
    }
}
