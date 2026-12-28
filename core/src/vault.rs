//! What only a password opens again: for a file that has secrets in it and leaves this Mac.

use crate::tr;
use anyhow::{Context, Result, anyhow, bail};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use serde::{Deserialize, Serialize};

/// What makes the key from a password belongs to the version and is not in the file: one that somebody made could
/// ask for all of the memory.
const VERSION: u32 = 1;
const MEMORY_KIB: u32 = 64 * 1024;
const PASSES: u32 = 3;
/// Goes into the seal, so that nobody can pass a file off as another version's.
const SEALED: &[u8] = b"yunfan backup 1";

#[derive(Serialize, Deserialize)]
struct Locked {
    yunfan_locked: u32,
    salt: String,
    nonce: String,
    data: String,
}

pub fn lock(plain: &[u8], password: &str) -> Result<Vec<u8>> {
    let (mut salt, mut nonce) = ([0; 16], [0; 24]);
    for bytes in [&mut salt[..], &mut nonce[..]] {
        getrandom::fill(bytes).map_err(|e| anyhow!("{e}"))?;
    }
    let data = cipher(password, &salt)?
        .encrypt(&nonce.into(), Payload { msg: plain, aad: SEALED })
        .map_err(|_| anyhow!(tr!("加密失败", "Could not encrypt")))?;
    let [salt, nonce, data] = [&salt[..], &nonce, &data].map(|bytes| STANDARD.encode(bytes));
    Ok(serde_json::to_vec_pretty(&Locked { yunfan_locked: VERSION, salt, nonce, data })?)
}

pub fn is_locked(bytes: &[u8]) -> bool {
    serde_json::from_slice::<Locked>(bytes).is_ok()
}

pub fn unlock(bytes: &[u8], password: &str) -> Result<Vec<u8>> {
    let locked: Locked = serde_json::from_slice(bytes)?;
    if locked.yunfan_locked != VERSION {
        bail!(tr!("这个文件来自更新版本的云帆，请先更新", "This file is from a newer Yunfan. Update first"));
    }
    if password.is_empty() {
        bail!(tr!("这个文件有密码", "This file has a password"));
    }
    let broken = || tr!("文件已损坏", "The file is damaged");
    let decode = |text: &str| STANDARD.decode(text).ok().with_context(broken);
    let nonce: [u8; 24] = decode(&locked.nonce)?.try_into().ok().with_context(broken)?;
    let data = decode(&locked.data)?;
    // The seal does not tell which of the two it is.
    cipher(password, &decode(&locked.salt)?)?
        .decrypt(&nonce.into(), Payload { msg: &data, aad: SEALED })
        .map_err(|_| anyhow!(tr!("密码不对，或文件已损坏", "Wrong password, or the file is damaged")))
}

/// Takes a moment on purpose: whoever tries out passwords has to wait as long for each.
fn cipher(password: &str, salt: &[u8]) -> Result<XChaCha20Poly1305> {
    let mut key = [0; 32];
    let params = Params::new(MEMORY_KIB, PASSES, 1, Some(key.len())).map_err(|e| anyhow!("{e}"))?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| anyhow!("{e}"))?;
    Ok(XChaCha20Poly1305::new(&key.into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_with_its_password_alone() {
        let locked = lock(b"secret", "p").unwrap();
        assert!(is_locked(&locked) && !is_locked(b"{}") && !is_locked(b"secret"));
        assert_eq!(unlock(&locked, "p").unwrap(), b"secret");
        assert!(unlock(&locked, "P").is_err() && unlock(&locked, "").is_err());
        // No two are alike, or it would show that nothing changed.
        assert_ne!(locked, lock(b"secret", "p").unwrap());
    }

    #[test]
    fn notices_a_change() {
        let mut file: Locked = serde_json::from_slice(&lock(b"secret", "p").unwrap()).unwrap();
        let mut data = STANDARD.decode(&file.data).unwrap();
        data[0] ^= 1;
        file.data = STANDARD.encode(data);
        assert!(unlock(&serde_json::to_vec(&file).unwrap(), "p").is_err());
        for (salt, nonce) in [("", ""), ("!", "AAAA")] {
            let file = Locked { yunfan_locked: 1, salt: salt.into(), nonce: nonce.into(), data: String::new() };
            assert!(unlock(&serde_json::to_vec(&file).unwrap(), "p").is_err());
        }
        file.yunfan_locked = 2;
        assert!(unlock(&serde_json::to_vec(&file).unwrap(), "p").unwrap_err().to_string().contains("更新"));
    }
}
