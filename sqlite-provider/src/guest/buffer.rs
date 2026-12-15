use super::{Memory, Ram, abi, scratch};
use scratch::ScratchMemory;
mod invoke;
mod response;
pub(super) struct Buffer {
    ram: Ram,
    claim: Option<scratch::Claim>,
}
impl Buffer {
    pub(super) fn new(need: usize) -> Result<Self, &'static str> {
        let mut ram = Ram::open().map_err(|_| "open shared RAM")?;
        let claim = ram
            .claim(need as u64)
            .map_err(|_| "SQL scratch allocation failed")?;
        Ok(Self {
            ram,
            claim: Some(claim),
        })
    }
    pub(super) fn release(&mut self) -> Result<(), &'static str> {
        if let Some(claim) = self.claim.take() {
            scratch::release(&mut self.ram, claim).map_err(|_| "SQL scratch release failed")?;
        }
        Ok(())
    }
}
impl Drop for Buffer {
    fn drop(&mut self) {
        let _ = self.release();
    }
}
const TRAMPOLINE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/sql-trampoline.wasm"));
