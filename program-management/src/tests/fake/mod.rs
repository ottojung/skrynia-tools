use super::{ID, SECRET};
use crate::ProgramId;
mod repo;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct Fake {
    pub files: RefCell<BTreeMap<ProgramId, Vec<u8>>>,
    pub events: RefCell<Vec<&'static str>>,
    pub locked: Cell<bool>,
    pub bad_verifier: Cell<bool>,
    pub fail_invalidate: Cell<bool>,
    pub fail_publish: Cell<bool>,
    pub fail_unlock: Cell<bool>,
}
