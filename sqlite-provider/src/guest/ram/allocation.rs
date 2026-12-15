use super::{Memory, Ram, scratch};
use scratch::ScratchMemory;
use skrynia_program_repository::{LOCK_AT, SCRATCH_TAG, cache::INITIAL_END};

impl Ram {
    pub(in super::super) fn claim(&mut self, need: u64) -> Result<scratch::Claim, i32> {
        self.ensure_at_least(INITIAL_END)?;
        let tag = SCRATCH_TAG as u8;
        // The shared registry lease protects only the arena metadata. It
        // never spans eval, network traffic, SQL, or object streaming.
        for _ in 0..100_000 {
            if self.cas(LOCK_AT, 0, tag)? == 0 {
                let result = scratch::claim(self, need);
                if self.cas(LOCK_AT, tag, 0)? != tag {
                    if let Ok(claim) = result {
                        let _ = scratch::release(self, claim);
                    }
                    return Err(-5);
                }
                return result;
            }
        }
        Err(-5)
    }
}
