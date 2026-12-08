//! Separate disposable kernel and public program ID with local HTTPS push.
use crate::{FakePush, Kernel, ReplyPlan, SubKeys, fixture, transport};
use std::path::{Path, PathBuf};
use webpush_sender::p1::HttpP1;
pub struct Ctx {
    _kernel: Kernel,
    pub io: HttpP1,
    pub push: FakePush,
    pub sub_keys: SubKeys,
    pub sub_json: Vec<u8>,
    pub tmp: PathBuf,
}
impl Ctx {
    pub fn new(art: &Path, tmp: &Path) -> Self {
        let kernel = Kernel::start(art, &tmp.join("kernel")).expect("ordinary kernel");
        let io = transport(&kernel);
        let push = FakePush::start(ReplyPlan::status(201));
        let (sub_json, sub_keys) = fixture();
        Self {
            _kernel: kernel,
            io,
            push,
            sub_keys,
            sub_json,
            tmp: tmp.into(),
        }
    }
}
