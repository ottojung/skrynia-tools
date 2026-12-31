use super::*;

mod service;
pub use service::Service;

#[derive(Default)]
pub struct Entropy(u64);
impl Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()> {
        self.0 += 1;
        bytes.fill(0);
        bytes[..8].copy_from_slice(&self.0.to_le_bytes());
        Ok(())
    }
}

pub fn unpack(frame: &[u8]) -> (Value, &[u8]) {
    let n = u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize;
    let header = serde_json::from_slice(&frame[4..4 + n]).unwrap();
    (header, &frame[4 + n..])
}

/// A fresh state and one user token of its root grant.
pub fn root(entropy: &mut Entropy) -> (State, String) {
    let mut state = State::default();
    let root = state.startup(entropy).unwrap().unwrap();
    let user = state.issue_credential(&root.id, &root.issuer_token, entropy);
    (state, user.unwrap().user_token)
}
