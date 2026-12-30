//! What the workspace does for computers nearby (`modules/drive/server/nearby.ts`): it knows who is there, and makes
//! tickets that only they can open.

use crate::nearby::{Offer, Ticket, Tickets};
use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD as BASE64};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    hmac,
};
use std::{
    collections::BTreeMap,
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

const NEARBY: &str = "ows-nearby-1";
/// Any time will do, as long as both go by it.
const START: i64 = 1_800_000_000_000;

pub struct Judge {
    start: Instant,
    /// By the computer's name, where it is and its secret.
    there: Mutex<BTreeMap<String, (String, [u8; 32])>>,
    pub rules: Mutex<Rules>,
}
pub struct Rules {
    /// The organization wants it.
    pub allowed: bool,
    /// How long a ticket holds.
    pub holds: Duration,
    /// How many tickets were asked for.
    pub asked: usize,
}
impl Default for Judge {
    fn default() -> Self {
        Self {
            start: Instant::now(),
            there: Mutex::default(),
            rules: Mutex::new(Rules {
                allowed: true,
                holds: Duration::from_secs(60),
                asked: 0,
            }),
        }
    }
}
fn lock<T>(shared: &Mutex<T>) -> MutexGuard<'_, T> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}
fn mac(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut made = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, key));
    for part in parts {
        made.update(part);
    }
    made.sign().as_ref().try_into().expect("32 bytes")
}

/// A ticket and the key of its exchange, for the one who has this secret.
pub fn ticket(
    secret: &[u8],
    nonce: [u8; 12],
    (file, revision, size, sha256): (&str, i64, u64, &str),
    expires: i64,
) -> (String, String) {
    let mut body = vec![1];
    body.extend(expires.to_be_bytes());
    body.extend(revision.to_be_bytes());
    body.extend(size.to_be_bytes());
    let digits = sha256.as_bytes().chunks(2);
    body.extend(digits.map(|two| {
        let two = str::from_utf8(two).expect("digits");
        u8::from_str_radix(two, 16).expect("digits")
    }));
    body.extend(file.as_bytes());
    let key = mac(secret, &[NEARBY.as_bytes(), b" ticket"]);
    let key = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).expect("32 bytes"));
    let sealed = Nonce::assume_unique_for_key(nonce);
    key.seal_in_place_append_tag(sealed, Aad::from(NEARBY), &mut body)
        .expect("it is short");
    let ticket = [nonce.as_slice(), &body].concat();
    let key = mac(secret, &[NEARBY.as_bytes(), b" exchange", &nonce]);
    (BASE64.encode(ticket), BASE64.encode(key))
}

impl Judge {
    fn now(&self) -> i64 {
        START + self.start.elapsed().as_millis() as i64
    }
    pub(super) fn offer(&self, computer: &str, address: &str) -> Option<Offer> {
        if !lock(&self.rules).allowed {
            return None;
        }
        let secret = made();
        lock(&self.there).insert(computer.to_owned(), (address.to_owned(), secret));
        Some(Offer {
            secret: BASE64.encode(secret),
            now: self.now(),
            again_after: 240_000,
        })
    }
    pub(super) fn leave(&self, computer: &str) {
        lock(&self.there).remove(computer);
    }
    /// Where the computers are that are there.
    pub fn there(&self) -> Vec<String> {
        let there = lock(&self.there);
        there.values().map(|(address, _)| address.clone()).collect()
    }
    /// Somebody says to be there who has not said it as this program does. The answer is the secret.
    pub fn put(&self, computer: &str, address: &str) -> [u8; 32] {
        let secret = made();
        lock(&self.there).insert(computer.to_owned(), (address.to_owned(), secret));
        secret
    }
    pub(super) fn ask(&self, file: (&str, i64, u64, &str), computer: &str) -> Option<Tickets> {
        let mut rules = lock(&self.rules);
        rules.asked += 1;
        if !rules.allowed {
            return None;
        }
        let expires = self.now() + rules.holds.as_millis() as i64;
        let there = lock(&self.there);
        let others = there.iter().filter(|(name, _)| *name != computer);
        let computers = others.map(|(_, (address, secret))| {
            let nonce = made::<32>()[..12].try_into().expect("12 bytes");
            let (ticket, key) = ticket(secret, nonce, file, expires);
            Ticket {
                address: address.clone(),
                ticket,
                key,
            }
        });
        Some(Tickets {
            size: file.2,
            sha256: file.3.to_owned(),
            computers: computers.collect(),
        })
    }
}
fn made<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).expect("the system has some");
    bytes
}
