//! Tokens, password hashes and Stripe's signatures. The code is the same on every system and
//! needs no library of the computer it runs on.

use super::{Error, Result};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use versalis::t;

pub fn random() -> String {
    let mut bytes = [0; 32];
    // Never issue a token when the system's random source cannot be used.
    getrandom::fill(&mut bytes).expect("OS random source unavailable");
    hex(&bytes)
}
/// A number that nobody can guess.
pub fn seed() -> u64 {
    getrandom::u64().expect("OS random source unavailable")
}
pub fn digest(text: &str) -> String {
    hex(&Sha256::digest(text))
}
/// The same as the bytes, for the challenge of a sign-in with Google.
pub fn fingerprint(text: &str) -> [u8; 32] {
    Sha256::digest(text).into()
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
pub fn equal(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.bytes().zip(b.bytes()) {
        diff |= std::hint::black_box(x ^ y);
    }
    std::hint::black_box(diff) == 0
}

const ROUNDS: u32 = 600_000;
/// Whether somebody may choose this password.
pub fn acceptable(value: &str) -> Result<()> {
    if value.chars().count() < 12 || value.len() > 512 {
        return Err(Error(422, t!("crypto.use_at_least_12").into()));
    }
    Ok(())
}
pub fn hash(value: &str) -> String {
    let salt = random();
    let key = hex(&derive(value.as_bytes(), salt.as_bytes(), ROUNDS));
    format!("pbkdf2-sha256${ROUNDS}${salt}${key}")
}
pub fn verify(value: &str, saved: &str) -> bool {
    let parts: Vec<_> = saved.split('$').collect();
    let ["pbkdf2-sha256", count, salt, hash] = parts.as_slice() else {
        return false;
    };
    let rounds = count.parse().unwrap_or(0);
    if !(1..=5_000_000).contains(&rounds) || value.len() > 512 {
        return false;
    }
    equal(
        &hex(&derive(value.as_bytes(), salt.as_bytes(), rounds)),
        hash,
    )
}
pub fn signature(secret: &str, message: &[u8]) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("Any length is a key");
    mac.update(message);
    hex(&mac.finalize().into_bytes())
}
fn derive(key: &[u8], salt: &[u8], rounds: u32) -> [u8; 32] {
    pbkdf2::pbkdf2_hmac_array::<Sha256, 32>(key, salt, rounds)
}

#[test]
fn standard_vectors() {
    assert_eq!(
        hex(&derive(b"password", b"salt", 1)),
        "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
    );
    assert_eq!(
        signature("key", b"The quick brown fox jumps over the lazy dog"),
        "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
}
/// Earlier releases used the crypto libraries of the system. Their passwords still open.
#[test]
fn passwords_of_earlier_releases() {
    let saved = "pbkdf2-sha256$600000$c63dcc32fd61d1a26c804c201ea8b95d8d850289cbc94f12963b47beeaf43057$7741fc3fe2367fbe94aea9d32b924aab558a22bdb117d60602b89a5ba166981e";
    assert!(verify("sample password 123", saved));
    assert!(!verify("sample password 124", saved));
    assert!(verify("admin", &hash("admin")));
}
