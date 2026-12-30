//! Stretches the guardian's code with Windows' own PBKDF2-SHA256, so the stored form can't be read back.
use super::wide;
use crate::config::Code;
use windows_sys::Win32::Security::Cryptography::*;

const ROUNDS: u64 = 300_000;

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn stretch(code: &str, salt: &str) -> Option<String> {
    let alg = wide("SHA256");
    let mut out = [0u8; 32];
    // SAFETY: every pointer is passed with its real length; the algorithm handle is closed once.
    let ok = unsafe {
        let mut h = std::ptr::null_mut();
        if BCryptOpenAlgorithmProvider(&mut h, alg.as_ptr(), std::ptr::null(), BCRYPT_ALG_HANDLE_HMAC_FLAG) != 0 {
            return None;
        }
        let e = BCryptDeriveKeyPBKDF2(
            h,
            code.as_ptr(),
            code.len() as u32,
            salt.as_ptr(),
            salt.len() as u32,
            ROUNDS,
            out.as_mut_ptr(),
            32,
            0,
        );
        BCryptCloseAlgorithmProvider(h, 0);
        e == 0
    };
    ok.then(|| hex(&out))
}

pub fn new_code(code: &str) -> Option<Code> {
    let mut salt = [0u8; 16];
    // SAFETY: the buffer is passed with its real length.
    if unsafe {
        BCryptGenRandom(
            std::ptr::null_mut(),
            salt.as_mut_ptr(),
            16,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    } != 0
    {
        return None;
    }
    let salt = hex(&salt);
    Some(Code {
        hash: stretch(code, &salt)?,
        salt,
    })
}

pub fn matches(code: &str, stored: &Code) -> bool {
    stretch(code, &stored.salt).is_some_and(|h| h == stored.hash)
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_the_right_code_matches() {
        let c = super::new_code("river-7").unwrap();
        assert!(super::matches("river-7", &c) && !super::matches("river-8", &c));
        assert_ne!(c, super::new_code("river-7").unwrap(), "each code gets its own salt");
    }
}
