use super::*;
use skrynia_grant_push::*;

/// A subscription of a child grant that has one pending delivery.
pub struct Subscribed {
    pub f: Fixture,
    pub grant: String,
    pub token: String,
    pub sub: SubscribeResult,
}

impl Subscribed {
    pub fn new() -> Self {
        let mut f = Fixture::new();
        f.metadata
            .startup_push(PushConfig::default(), &mut f.random)
            .unwrap();
        let (grant, token) = f.child(spec("board/*", 100_000, 10));
        let request = request(&f, Some(&token));
        let sub = f.metadata.subscribe(request, &mut f.random).unwrap();
        assert!(!sub.deduped);
        let grant = grant.id;
        let s = Self {
            f,
            grant,
            token,
            sub,
        };
        assert_eq!(s.used(), 2048 + 4096);
        let m = &s.f.metadata;
        m.create(&s.token, "board/one", &version(m, b"x")).unwrap();
        s
    }

    pub fn used(&self) -> u64 {
        let view = self.f.metadata.inspect(&self.grant, &self.token);
        view.unwrap().usage.bytes
    }

    /// A receipt for the delivery that is due at this time.
    pub fn receipt(&self, now: u64, outcome: Outcome, attempts: u32, next_at: u64) -> Receipt {
        let due = self.f.metadata.due(now, 100).unwrap().pop().unwrap();
        Receipt {
            id: self.sub.id.clone(),
            generation: due.pending.generation,
            outcome,
            attempts,
            next_at,
            record_hash: record_hash(&due.subscription),
        }
    }
}
