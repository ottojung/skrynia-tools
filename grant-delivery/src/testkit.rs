//! Deterministic injected clock and randomness for integration tests.
use webpush_sender::clock::Clock;

pub struct FixedClock(pub u64);
impl Clock for FixedClock {
    fn now_ms(&self) -> u64 {
        self.0
    }
    fn sleep_ms(&self, _: u64) {}
}

pub struct FixedRng(pub u8);
impl webpush_sender::push::Rng for FixedRng {
    fn fill(&self, out: &mut [u8]) {
        for b in out {
            *b = self.0.max(1);
        }
    }
}
