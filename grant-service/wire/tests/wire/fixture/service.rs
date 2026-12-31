use super::*;
use std::collections::BTreeMap;

/// Plans each framed request and applies its mutation in memory.
pub struct Service {
    entropy: Entropy,
    state: State,
    objects: BTreeMap<String, Vec<u8>>,
    pub token: String,
}

impl Service {
    pub fn new() -> Self {
        let mut entropy = Entropy::default();
        let (state, token) = root(&mut entropy);
        Self {
            entropy,
            state,
            objects: BTreeMap::new(),
            token,
        }
    }

    pub fn call(&mut self, header: Value, body: &[u8], commit: bool) -> (Value, Vec<u8>) {
        let raw = encode(&header, body).unwrap();
        let (req, body) = decode(&raw).unwrap();
        let read = |k: &str| Ok(self.objects.get(k).cloned());
        let p = plan(&self.state, req, body, &mut self.entropy, read).unwrap();
        let (h, data) = unpack(&p.reply);
        if let Some((candidate, change)) = p.mutation {
            assert_eq!(h["ok"], true);
            if commit {
                self.apply(change);
                self.state = candidate;
            }
        }
        (h, data.to_vec())
    }

    fn apply(&mut self, change: Change) {
        match change {
            Change::Put { key, bytes } => drop(self.objects.insert(key, bytes)),
            Change::Delete { key } => drop(self.objects.remove(&key)),
            Change::Metadata => (),
            Change::Revoke {
                removed_subscriptions,
            } => assert!(removed_subscriptions.is_empty()),
            Change::PutStaged { .. } => panic!("buffered plan returned staged change"),
        }
    }
}
