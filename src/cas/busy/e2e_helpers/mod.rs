mod accept;
mod observe;
mod read;
mod reply;
mod server;
use super::SkryniaClient;
pub(super) use server::srv;
use sha2::{Digest, Sha256};

pub(super) fn fr(b: Vec<u8>, st: u8) -> Vec<u8> {
    let mut f = vec![1, st];
    f.extend_from_slice(&(b.len() as u32).to_le_bytes());
    f.extend(b);
    f
}
pub(super) fn applied(v: &[u8]) -> Vec<u8> {
    fr(Sha256::digest(v).to_vec(), 0)
}
pub(super) fn caps() -> (String, String) {
    let w = [7u8; 32];
    (hex::encode(Sha256::digest(w)), hex::encode(w))
}
pub(super) fn client(url: &str, rc: &str, wc: &str) -> anyhow::Result<SkryniaClient> {
    SkryniaClient::new(url, "edgecap123456789012345678901234", rc, Some(wc))
}
