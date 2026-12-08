//! Program-ID invocation fixture shared by host-side tests.
use super::fake;
use crate::repository;

/// Seed one invocation of `program` under `id`, with `payload` after the ID.
pub fn seed(id: &[u8; 32], program: &[u8], payload: &[u8]) -> (i32, i32, i32) {
    let frame = [&id[..], payload].concat();
    let path = repository::path(id);
    fake::seed(
        frame,
        vec![(
            String::from_utf8_lossy(&path).into_owned(),
            program.to_vec(),
        )],
    )
}
