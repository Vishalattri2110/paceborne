// SPDX-License-Identifier: Apache-2.0
//! The code that opens the app. Only a slow hash of it is kept.

use argon2::{Algorithm, Argon2, Params, Version};

/// Shorter ones are found by trying.
pub const SHORTEST: usize = 6;

fn hash(code: &str, salt: &[u8]) -> Option<[u8; 32]> {
    // 19 MiB, two passes, one lane: the least that OWASP advises, and quick enough at every start.
    let params = Params::new(19_456, 2, 1, Some(32)).ok()?;
    let mut out = [0; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(code.as_bytes(), salt, &mut out)
        .ok()?;
    Some(out)
}

/// What is kept: the salt and the hash.
pub fn keep(code: &str) -> Option<Vec<u8>> {
    let mut out = vec![0; 16];
    getrandom::fill(&mut out).ok()?;
    let hash = hash(code, &out)?;
    out.extend(hash);
    Some(out)
}

pub fn fits(code: &str, kept: &[u8]) -> bool {
    let Some((salt, old)) = kept.split_at_checked(16) else { return false };
    let Some(new) = hash(code, salt) else { return false };
    // Every byte is looked at, so the time tells nothing.
    old.len() == new.len() && old.iter().zip(new).fold(0, |all, (a, b)| all | (a ^ b)) == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_code_fits() {
        let (a, b) = (keep("482913").unwrap(), keep("482913").unwrap());
        assert_ne!(a, b);
        assert!(fits("482913", &a) && fits("482913", &b));
        assert!(!fits("482914", &a) && !fits("", &a) && !fits("482913", &a[..20]) && !fits("482913", &[]));
    }
}
