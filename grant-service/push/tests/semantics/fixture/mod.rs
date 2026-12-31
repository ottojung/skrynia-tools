use super::*;

mod names;
mod requests;
pub use names::*;

#[derive(Default)]
pub struct Entropy(u64);
impl Random for Entropy {
    fn fill(&mut self, out: &mut [u8]) -> ModelResult<()> {
        self.0 += 1;
        out.fill(0);
        out[..8].copy_from_slice(&self.0.to_le_bytes());
        Ok(())
    }
}

pub struct F {
    pub grants: State,
    pub push: PushState,
    pub r: Entropy,
    pub token: String,
    pub root_id: String,
}

impl F {
    pub fn new() -> Self {
        let mut r = Entropy::default();
        let mut grants = State::default();
        let root = grants.startup(&mut r).unwrap().unwrap();
        let user = grants
            .issue_credential(&root.id, &root.issuer_token, &mut r)
            .unwrap();
        let mut push = PushState::default();
        push.startup(&mut r).unwrap();
        Self {
            grants,
            push,
            r,
            token: user.user_token,
            root_id: root.id,
        }
    }

    pub fn keys(&self) -> Keys {
        Keys {
            p256dh: self.push.vapid.as_ref().unwrap().public_key.clone(),
            auth: Base64UrlUnpadded::encode_string(&[7; 16]),
        }
    }
}
