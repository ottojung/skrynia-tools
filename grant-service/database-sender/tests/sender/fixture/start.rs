use super::*;

struct Entropy(u64);
impl Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> model::Result<()> {
        for b in bytes {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *b = (self.0 >> 32) as u8;
        }
        Ok(())
    }
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let m = Metadata::new(Database::initialize(&dir.path().join("grant.db")).unwrap());
        m.initialize().unwrap();
        let mut random = Entropy(42);
        let root = m.startup(&mut random).unwrap().unwrap();
        let user = m.issue(&root.id, &root.issuer_token, &mut random).unwrap();
        m.startup_push(PushConfig::default(), &mut random).unwrap();
        let request = Registration {
            token: Some(&user.user_token),
            capability: None,
            locations: "board/*",
            events: None,
            endpoint: "https://example.com/push",
            keys: Keys {
                p256dh: m.vapid().unwrap(),
                auth: "AAAAAAAAAAAAAAAAAAAAAA".into(),
            },
        };
        m.subscribe(request, &mut random).unwrap();
        Self {
            _dir: dir,
            metadata: m,
            user: user.user_token,
        }
    }
}
