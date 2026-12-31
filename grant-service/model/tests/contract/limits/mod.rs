use super::*;

mod exact_key;
mod positive;
mod shrink;
mod tight;

fn spec(bytes: u64, objects: u64) -> GrantSpec {
    GrantSpec {
        locations: "x.*".into(),
        operations: Operation::ALL.to_vec(),
        max_bytes: bytes,
        max_objects: objects,
    }
}
