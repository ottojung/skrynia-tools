use crate::{FakePush, Kernel, ReplyPlan, SubKeys, fixture, transport};
use std::path::{Path, PathBuf};
use webpush_sender::p1::HttpP1;

pub struct Ctx {
    pub art: PathBuf,
    pub tmp: PathBuf,
    _kernel: Kernel,
    pub io: HttpP1,
    pub push: FakePush,
    pub sub_keys: SubKeys,
    pub sub_json: Vec<u8>,
    pub sender_cap: [u8; 32],
    pub ns: [u8; 32],
    pub key: Vec<u8>,
}
impl Ctx {
    pub fn new(art: &Path, tmp: &Path) -> Self {
        let kernel = Kernel::start(art, &tmp.join("kernel")).expect("kernel");
        let io = transport(&kernel);
        let push = FakePush::start(ReplyPlan::status(201));
        let (sub_json, sub_keys) = fixture();
        Self {
            art: art.into(),
            tmp: tmp.into(),
            _kernel: kernel,
            io,
            push,
            sub_keys,
            sub_json,
            sender_cap: [7u8; 32],
            ns: [9u8; 32],
            key: b"notice/alpha".to_vec(),
        }
    }
}
