#[cfg(target_arch = "wasm32")]
pub struct Abi;
#[cfg(target_arch = "wasm32")]
mod imp;
#[cfg(any(target_arch = "wasm32", test))]
mod transfer;
#[cfg(test)]
mod transfer_tests;
#[cfg(target_arch = "wasm32")]
pub(super) use super::abi;
#[cfg(target_arch = "wasm32")]
pub(super) use transfer::write_all;

pub trait Host {
    fn open(&mut self, path: &[u8], mode: u32) -> Result<i32, i32>;
    fn read(&mut self, fd: i32, dst: &mut [u8]) -> Result<usize, i32>;
    fn close(&mut self, fd: i32) -> Result<(), i32>;
    fn invoke(&mut self, publish: bool, path: &[u8]) -> Option<i32>;
}
