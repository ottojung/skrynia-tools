//! Request helper for admin list release regressions.
use super::list_release_lock::Fake;
use crate::cases::support::{MemDisk, Rng};
use skrynia_native_service::{
    cap::Eval,
    handle::handle,
    reg::Registry,
    wdec::decode_res,
    wenc::encode_req,
    wire::{Request, Response},
};

struct Echo;
impl Eval for Echo {
    type Err = ();
    fn eval(
        &self,
        code: &[u8],
        _: &[u8],
        _: Option<&mut dyn FnMut(&[u8]) -> Result<Vec<u8>, i32>>,
    ) -> Result<Vec<u8>, ()> {
        Ok(code.to_vec())
    }
}

pub fn call(r: &Registry, d: &MemDisk, l: &Fake, req: &Request) -> Response {
    decode_res(&handle(r, d, l, &Rng(0), &Echo, &encode_req(req))).unwrap()
}
