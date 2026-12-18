//! Password and session tokens for the DJ remote.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const ROUNDS: u32 = 100_000;
/// A login stays valid for one long party night.
pub const SESSION_TTL: Duration = Duration::from_secs(16 * 3600);
pub const MIN_PASSWORD_LEN: usize = 4;

/// Salted, iterated SHA-256 of the password (never the password itself).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredPassword {
    pub salt: String,
    pub hash: String,
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("system random source");
    hex::encode(buf)
}

fn derive(salt: &str, password: &str) -> String {
    let mut h = Sha256::digest(format!("{salt}:{password}").as_bytes());
    for _ in 1..ROUNDS {
        h = Sha256::digest(h);
    }
    hex::encode(h)
}

impl StoredPassword {
    pub fn new(password: &str) -> Self {
        let salt = random_hex(16);
        let hash = derive(&salt, password);
        Self { salt, hash }
    }

    pub fn verify(&self, password: &str) -> bool {
        let candidate = derive(&self.salt, password);
        constant_time_eq(candidate.as_bytes(), self.hash.as_bytes())
    }
}

/// Compares secrets without leaking where they differ.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Logged-in remote sessions.
#[derive(Debug, Default)]
pub struct Sessions {
    tokens: HashMap<String, Instant>,
}

impl Sessions {
    pub fn create(&mut self) -> String {
        self.prune();
        let token = random_hex(24);
        self.tokens
            .insert(token.clone(), Instant::now() + SESSION_TTL);
        token
    }

    pub fn valid(&self, token: &str) -> bool {
        self.tokens
            .get(token)
            .is_some_and(|exp| *exp > Instant::now())
    }

    /// Logs everybody out (e.g. after a password change).
    pub fn clear(&mut self) {
        self.tokens.clear();
    }

    fn prune(&mut self) {
        let now = Instant::now();
        self.tokens.retain(|_, exp| *exp > now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_verifies_and_is_salted() {
        let a = StoredPassword::new("disco");
        let b = StoredPassword::new("disco");
        assert!(a.verify("disco"));
        assert!(!a.verify("Disco"));
        assert_ne!(a.hash, b.hash);
        assert!(!a.hash.contains("disco"));
    }

    #[test]
    fn sessions() {
        let mut s = Sessions::default();
        let t = s.create();
        assert!(s.valid(&t));
        assert!(!s.valid("nope"));
        s.clear();
        assert!(!s.valid(&t));
    }
}
