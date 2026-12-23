//! Codes of authenticator apps (TOTP, RFC 6238: SHA-1, 30 seconds, 6 digits)
//! and the key that seals their secrets in the database.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use rand::{rngs::OsRng, RngCore};
use ring::{
    aead::{Aad, LessSafeKey, Nonce, UnboundKey, AES_256_GCM, NONCE_LEN},
    hmac,
};
use uuid::Uuid;

const STEP_SECONDS: i64 = 30;
/// Characters of each group of a recovery code, and how many groups (80 bits).
const GROUP: usize = 4;

/// Seals the secrets. Whoever copies the database alone can't make codes.
pub struct TwoFactorKey(LessSafeKey);

impl std::fmt::Debug for TwoFactorKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TwoFactorKey(..)")
    }
}

impl TwoFactorKey {
    pub fn new(key: &str) -> Result<Self, String> {
        let bytes = B64.decode(key).map_err(|_| "not base64url".to_string())?;
        UnboundKey::new(&AES_256_GCM, &bytes)
            .map(|k| Self(LessSafeKey::new(k)))
            .map_err(|_| "must have 32 bytes".into())
    }

    /// Tied to the account: a secret copied to another row doesn't open.
    pub fn seal(&self, user: Uuid, secret: &[u8]) -> Result<Vec<u8>, String> {
        let mut nonce = [0u8; NONCE_LEN];
        OsRng.fill_bytes(&mut nonce);
        let mut sealed = secret.to_vec();
        self.0
            .seal_in_place_append_tag(
                Nonce::assume_unique_for_key(nonce),
                Aad::from(user.as_bytes()),
                &mut sealed,
            )
            .map_err(|e| e.to_string())?;
        Ok([nonce.as_slice(), &sealed].concat())
    }

    pub fn open(&self, user: Uuid, sealed: &[u8]) -> Result<Vec<u8>, String> {
        let (nonce, data) = sealed
            .split_at_checked(NONCE_LEN)
            .ok_or("sealed secret too short")?;
        let nonce = Nonce::try_assume_unique_for_key(nonce).map_err(|e| e.to_string())?;
        let mut data = data.to_vec();
        self.0
            .open_in_place(nonce, Aad::from(user.as_bytes()), &mut data)
            .map(|s| s.to_vec())
            .map_err(|_| "sealed with another key".into())
    }
}

/// A new value for `TWO_FACTOR_KEY`.
pub fn generate_key() -> String {
    let mut bytes = [0u8; 32];
    OsRng.fill_bytes(&mut bytes);
    B64.encode(bytes)
}

pub fn generate_secret() -> Vec<u8> {
    let mut bytes = vec![0u8; 20];
    OsRng.fill_bytes(&mut bytes);
    bytes
}

/// As authenticator apps read it (RFC 4648, without padding).
pub fn base32(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut out = String::new();
    for chunk in bytes.chunks(5) {
        let mut block = [0u8; 8];
        block[3..3 + chunk.len()].copy_from_slice(chunk);
        let n = u64::from_be_bytes(block);
        for i in 0..(chunk.len() * 8).div_ceil(5) {
            out.push(ALPHABET[(n >> (35 - 5 * i) & 31) as usize] as char);
        }
    }
    out
}

/// `ABCD-EFGH-IJKL-MNOP`.
pub fn generate_recovery_code() -> String {
    let mut bytes = [0u8; 10];
    OsRng.fill_bytes(&mut bytes);
    let code = base32(&bytes);
    let groups: Vec<&str> = (0..code.len())
        .step_by(GROUP)
        .map(|i| &code[i..i + GROUP])
        .collect();
    groups.join("-")
}

/// What was typed, without the spaces, hyphens and case that don't matter.
pub fn normalize_code(typed: &str) -> String {
    typed
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_ascii_uppercase()
}

fn code_at(secret: &[u8], step: i64) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = hmac::sign(&key, &step.to_be_bytes());
    let t = tag.as_ref();
    let at = (t[19] & 15) as usize;
    let n = u32::from_be_bytes([t[at] & 0x7f, t[at + 1], t[at + 2], t[at + 3]]);
    format!("{:06}", n % 1_000_000)
}

/// The code of an instant (for tests and for the first setup).
pub fn code(secret: &[u8], unix_seconds: i64) -> String {
    code_at(secret, unix_seconds / STEP_SECONDS)
}

/// The step a code belongs to: the current one, or a neighbour, for clocks
/// that are a little off.
pub fn matching_step(secret: &[u8], typed: &str, unix_seconds: i64) -> Option<i64> {
    let now = unix_seconds / STEP_SECONDS;
    [now, now - 1, now + 1].into_iter().find(|step| {
        crate::crypto::constant_time_eq(code_at(secret, *step).as_bytes(), typed.as_bytes())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_follow_the_rfc() {
        let secret = b"12345678901234567890";
        for (at, expected) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_234_567_890, "005924"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(code(secret, at), expected);
        }
        assert_eq!(matching_step(secret, "287082", 59 + 30), Some(1));
        assert_eq!(matching_step(secret, "287082", 59 + 60), None);
        assert_eq!(base32(secret), "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ");
        assert_eq!(base32(b"foob"), "MZXW6YQ");
    }

    #[test]
    fn secrets_open_only_with_their_key_and_account() {
        let key = TwoFactorKey::new(&generate_key()).unwrap();
        let (ana, bia) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let sealed = key.seal(ana, b"secret").unwrap();
        assert_eq!(key.open(ana, &sealed).unwrap(), b"secret");
        assert!(key.open(bia, &sealed).is_err());
        let other = TwoFactorKey::new(&generate_key()).unwrap();
        assert!(other.open(ana, &sealed).is_err());
        assert!(key.open(ana, b"short").is_err());
        assert!(TwoFactorKey::new("abc").is_err());
    }

    #[test]
    fn recovery_codes_are_easy_to_type() {
        let code = generate_recovery_code();
        assert_eq!(code.len(), 19);
        assert_eq!(
            normalize_code(&code.to_lowercase().replace('-', " ")),
            code.replace('-', "")
        );
    }
}
