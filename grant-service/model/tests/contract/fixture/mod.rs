use super::*;

mod grants;
#[derive(Default)]
pub struct Counter(u64);
impl Random for Counter {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()> {
        self.0 += 1;
        bytes.fill(0);
        bytes[..8].copy_from_slice(&self.0.to_le_bytes());
        Ok(())
    }
}

pub struct Fixture {
    pub state: State,
    pub random: Counter,
    pub root: IssuedGrant,
    pub token: IssuedCredential,
}

impl Fixture {
    pub fn new() -> Self {
        let mut state = State::default();
        let mut random = Counter::default();
        let root = state.startup(&mut random).unwrap().unwrap();
        let token = state
            .issue_credential(&root.id, &root.issuer_token, &mut random)
            .unwrap();
        Self {
            state,
            random,
            root,
            token,
        }
    }
}
