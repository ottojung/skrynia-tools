use super::EIO;
use skrynia_grant_model::{Error, Random};
use skrynia_native_service::direct::fill;

#[link(wasm_import_module = "skrynia_v3_3")]
unsafe extern "C" {
    fn now() -> i64;
}

pub(super) fn clock() -> Result<u64, i32> {
    u64::try_from(unsafe { now() }).map_err(|_| EIO)
}

pub(super) struct Entropy;
impl Random for Entropy {
    fn fill(&mut self, b: &mut [u8]) -> Result<(), Error> {
        fill(b).map_err(|_| Error::RandomFailed)
    }
}
