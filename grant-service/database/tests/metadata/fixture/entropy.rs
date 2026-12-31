use super::*;

#[derive(Clone)]
pub struct Entropy(pub u64);
impl Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> skrynia_grant_model::Result<()> {
        for b in bytes {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            *b = (self.0 >> 32) as u8;
        }
        Ok(())
    }
}
