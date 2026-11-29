//! Counting fake mutation lock for admin list release regressions.
use skrynia_native_service::MutLock;
use std::cell::Cell;

pub struct Fake {
    pub busy: bool,
    pub acquire_err: bool,
    pub release_err: bool,
    pub acquires: Cell<usize>,
    pub releases: Cell<usize>,
}

impl Fake {
    pub fn new() -> Self {
        Self {
            busy: false,
            acquire_err: false,
            release_err: false,
            acquires: Cell::new(0),
            releases: Cell::new(0),
        }
    }
}

impl MutLock for Fake {
    type Err = ();
    fn try_acquire(&self) -> Result<bool, ()> {
        self.acquires.set(self.acquires.get() + 1);
        match (self.acquire_err, self.busy) {
            (true, _) => Err(()),
            (_, true) => Ok(false),
            _ => Ok(true),
        }
    }
    fn release(&self) -> Result<(), ()> {
        self.releases.set(self.releases.get() + 1);
        if self.release_err { Err(()) } else { Ok(()) }
    }
}
