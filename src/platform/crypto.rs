//! The same password format on both hosts. Use the OS crypto libraries for
//! PBKDF2 and Stripe's HMAC, including explicit lengths for UTF-8 input.
use super::{Error, Result};
use sha2::{Digest, Sha256};

pub fn random() -> String {
    let mut bytes = [0; 32];
    // Both OS providers fill the whole buffer on success. Never issue a token
    // when the system's random source cannot be used.
    #[cfg(windows)]
    let ok = {
        #[link(name = "bcrypt")]
        unsafe extern "system" {
            fn BCryptGenRandom(h: *mut std::ffi::c_void, buf: *mut u8, len: u32, flags: u32)
            -> i32;
        }
        // SAFETY: BCRYPT_USE_SYSTEM_PREFERRED_RNG accepts a null handle.
        unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), 32, 2) == 0 }
    };
    #[cfg(not(windows))]
    let ok = {
        #[link(name = "crypto")]
        unsafe extern "C" {
            fn RAND_bytes(buf: *mut u8, len: i32) -> i32;
        }
        // SAFETY: the output length is exactly the writable slice length.
        unsafe { RAND_bytes(bytes.as_mut_ptr(), 32) == 1 }
    };
    assert!(ok, "OS random source unavailable");
    hex(&bytes)
}
pub fn digest(text: &str) -> String {
    hex(&Sha256::digest(text))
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
pub fn password(value: &str) -> Result<String> {
    if value.chars().count() < 12 || value.len() > 512 {
        return Err(Error(
            422,
            "Use at least 12 characters and at most 512 bytes.".into(),
        ));
    }
    let salt = random();
    Ok(format!(
        "pbkdf2-sha256${ROUNDS}${salt}${}",
        hex(&derive(value.as_bytes(), salt.as_bytes(), ROUNDS)?)
    ))
}
pub fn verify(value: &str, saved: &str) -> Result<bool> {
    let parts: Vec<_> = saved.split('$').collect();
    let ["pbkdf2-sha256", count, salt, hash] = parts.as_slice() else {
        return Ok(false);
    };
    let rounds = count.parse().unwrap_or(0);
    if !(1..=5_000_000).contains(&rounds) || value.len() > 512 {
        return Ok(false);
    }
    Ok(equal(
        &hex(&derive(value.as_bytes(), salt.as_bytes(), rounds)?),
        hash,
    ))
}
pub fn signature(secret: &str, message: &[u8]) -> Result<String> {
    derive(secret.as_bytes(), message, 0).map(|mac| hex(&mac))
}

#[cfg(windows)]
fn derive(key: &[u8], data: &[u8], rounds: u32) -> Result<[u8; 32]> {
    type Handle = *mut std::ffi::c_void;
    #[link(name = "bcrypt")]
    unsafe extern "system" {
        fn BCryptOpenAlgorithmProvider(
            h: *mut Handle,
            name: *const u16,
            provider: *const u16,
            flags: u32,
        ) -> i32;
        fn BCryptCloseAlgorithmProvider(h: Handle, flags: u32) -> i32;
        fn BCryptDeriveKeyPBKDF2(
            h: Handle,
            key: *const u8,
            k: u32,
            data: *const u8,
            n: u32,
            rounds: u64,
            out: *mut u8,
            len: u32,
            flags: u32,
        ) -> i32;
        fn BCryptHash(
            h: Handle,
            key: *const u8,
            k: u32,
            data: *const u8,
            n: u32,
            out: *mut u8,
            len: u32,
        ) -> i32;
    }
    let name: Vec<_> = "SHA256\0".encode_utf16().collect();
    let mut h = std::ptr::null_mut();
    let mut out = [0; 32];
    // SAFETY: NUL-terminated provider name, input slices live through the calls,
    // output is an owned 32-byte buffer. The HMAC provider is closed on both paths.
    unsafe {
        if BCryptOpenAlgorithmProvider(&mut h, name.as_ptr(), std::ptr::null(), 8) != 0 {
            return Err(Error::internal());
        }
        let status = if rounds == 0 {
            BCryptHash(
                h,
                key.as_ptr(),
                key.len() as _,
                data.as_ptr(),
                data.len() as _,
                out.as_mut_ptr(),
                32,
            )
        } else {
            BCryptDeriveKeyPBKDF2(
                h,
                key.as_ptr(),
                key.len() as _,
                data.as_ptr(),
                data.len() as _,
                rounds.into(),
                out.as_mut_ptr(),
                32,
                0,
            )
        };
        BCryptCloseAlgorithmProvider(h, 0);
        if status != 0 {
            return Err(Error::internal());
        }
    }
    Ok(out)
}

#[cfg(not(windows))]
fn derive(key: &[u8], data: &[u8], rounds: u32) -> Result<[u8; 32]> {
    type Md = *const std::ffi::c_void;
    #[link(name = "crypto")]
    unsafe extern "C" {
        fn EVP_sha256() -> Md;
        fn PKCS5_PBKDF2_HMAC(
            key: *const u8,
            k: i32,
            data: *const u8,
            n: i32,
            rounds: i32,
            md: Md,
            len: i32,
            out: *mut u8,
        ) -> i32;
        fn HMAC(
            md: Md,
            key: *const u8,
            k: i32,
            data: *const u8,
            n: usize,
            out: *mut u8,
            len: *mut u32,
        ) -> *mut u8;
    }
    let mut out = [0; 32];
    // SAFETY: explicit bounded input lengths and 32 bytes of private storage for SHA-256.
    let ok = unsafe {
        let md = EVP_sha256();
        if rounds == 0 {
            let mut size = 0;
            !HMAC(
                md,
                key.as_ptr(),
                key.len() as _,
                data.as_ptr(),
                data.len(),
                out.as_mut_ptr(),
                &mut size,
            )
            .is_null()
                && size == 32
        } else {
            PKCS5_PBKDF2_HMAC(
                key.as_ptr(),
                key.len() as _,
                data.as_ptr(),
                data.len() as _,
                rounds as _,
                md,
                32,
                out.as_mut_ptr(),
            ) == 1
        }
    };
    if ok { Ok(out) } else { Err(Error::internal()) }
}

#[test]
fn standard_vectors() {
    assert_eq!(
        hex(&derive(b"password", b"salt", 1).unwrap()),
        "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b"
    );
    assert_eq!(
        signature("key", b"The quick brown fox jumps over the lazy dog").unwrap(),
        "f7bc83f430538424b13298e6aa6fb143ef4d59a14946175997479dbc2d1a3cd8"
    );
}
