//! Private local delivery receipt, byte-compatible with the grant service's
//! consumer (`grant-service/push/src/receipt.rs`).
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Ack,
    Retry,
    Retire,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Receipt {
    pub id: String,
    pub generation: u64,
    pub outcome: Outcome,
    pub attempts: u32,
    pub next_at: u64,
    pub record_hash: String,
}

fn hex(s: &str, len: usize) -> bool {
    s.len() == len
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// SHA256 over the compact JSON array of the delivery-relevant subscription
/// identity. A later endpoint/key/capability refresh changes it, so a stale
/// retirement cannot remove the changed subscription.
pub fn record_hash(endpoint: &str, p256dh: &str, auth: &str, cap_hash: &str) -> String {
    let bytes = serde_json::to_vec(&[endpoint, p256dh, auth, cap_hash]).expect("string array");
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(&bytes) {
        out.push(char::from_digit((b >> 4) as u32, 16).unwrap());
        out.push(char::from_digit((b & 15) as u32, 16).unwrap());
    }
    out
}

pub fn valid(r: &Receipt) -> bool {
    hex(&r.id, 32)
        && hex(&r.record_hash, 64)
        && r.generation > 0
        && match r.outcome {
            Outcome::Ack => r.attempts == 0 && r.next_at == 0,
            Outcome::Retry => r.attempts > 0 && r.next_at > 0,
            Outcome::Retire => r.next_at == 0,
        }
}

pub fn name(r: &Receipt) -> String {
    let outcome = match r.outcome {
        Outcome::Ack => "ack",
        Outcome::Retry => "retry",
        Outcome::Retire => "retire",
    };
    format!(
        "{}-{:020}-{outcome}-{:010}-{:020}-{}.json",
        r.id, r.generation, r.attempts, r.next_at, r.record_hash
    )
}

pub fn parse(bytes: &[u8]) -> webpush_sender::Result<Receipt> {
    if bytes.len() > 4096 {
        return Err(webpush_sender::Error::Wire("grant-receipt-file"));
    }
    let receipt: Receipt =
        serde_json::from_slice(bytes).map_err(|_| webpush_sender::Error::Wire("grant-receipt"))?;
    if !valid(&receipt) {
        return Err(webpush_sender::Error::Wire("grant-receipt-invalid"));
    }
    Ok(receipt)
}
