use super::{Memory, Ram, scratch};
use scratch::ScratchMemory;
use skrynia_program_repository::{LOCK_AT, SCRATCH_TAG, cache::INITIAL_END};

#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn now() -> i64;
}

impl Ram {
    pub(in super::super) fn claim(&mut self, need: u64) -> Result<scratch::Claim, i32> {
        self.ensure_at_least(INITIAL_END)?;
        let tag = SCRATCH_TAG as u8;
        // The shared registry lease protects only the arena metadata. It
        // never spans eval, network traffic, SQL, or object streaming.
        let deadline = unsafe { now() }.checked_add(15_000).ok_or(-5)?;
        loop {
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
            // The kernel exposes no sleep import. Poll the cheap clock
            // instead of flooding flock/mmap with failed CAS attempts.
            let t = unsafe { now() };
            if t < 0 || t >= deadline {
                return Err(-5);
            }
            let pause = t + 1;
            while unsafe { now() } < pause {
                std::hint::spin_loop();
            }
        }
    }
}
