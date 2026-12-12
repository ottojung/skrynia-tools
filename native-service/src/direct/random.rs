//! Kernel entropy for secret ID minting.
use super::{abi, mut_ptr, status};

/// Fill every byte from the kernel entropy import. Empty fills succeed.
pub fn fill(out: &mut [u8]) -> Result<(), i32> {
    if out.is_empty() {
        return Ok(());
    }
    let bits = (out.len() as u64).checked_mul(8).ok_or(super::ERANGE)?;
    status(unsafe { abi::secure_random_bits(mut_ptr(out), bits) })
}

pub struct Random;

impl crate::cap::Random for Random {
    type Err = i32;
    fn fill(&self, out: &mut [u8]) -> Result<(), i32> {
        fill(out)
    }
}
