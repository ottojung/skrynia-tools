/// Secure random bytes for secret ID minting.
pub trait Random {
    type Err;
    fn fill(&self, out: &mut [u8]) -> Result<(), Self::Err>;
}
