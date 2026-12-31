/// The change log may hold this share of the replicated rows. The floor
/// keeps very small installations from needing full passes.
#[derive(Clone, Copy, Debug)]
pub struct Limit {
    pub percent: u64,
    pub floor: u64,
}

impl Default for Limit {
    fn default() -> Self {
        Self {
            percent: 25,
            floor: 10_000,
        }
    }
}
