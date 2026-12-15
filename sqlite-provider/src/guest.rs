//! Ordinary WASM guest binding to the optional operator-configured SQL FFI.
use crate::{Batch, MAX_FRAME, Reply};

#[link(wasm_import_module = "syscall")]
unsafe extern "C" {
    fn sql_batch(input: u64, length: u64, output: u64, capacity: u64) -> i64;
    fn sql_publication(input: u64, length: u64, output: u64, capacity: u64) -> i64;
}

/// Errors indicate an unknown outcome; never replay a mutation automatically.
/// A Reply::Rejected, in contrast, confirms that the transaction did not commit.
pub fn transact(batch: &Batch, capacity: usize) -> Result<Reply, &'static str> {
    invoke(batch, capacity, sql_batch)
}

pub fn publish(
    batch: &crate::PublicationBatch<'_>,
    capacity: usize,
) -> Result<Reply, &'static str> {
    invoke(batch, capacity, sql_publication)
}

fn invoke(
    batch: &impl serde::Serialize,
    capacity: usize,
    ffi: unsafe extern "C" fn(u64, u64, u64, u64) -> i64,
) -> Result<Reply, &'static str> {
    if !(128..=MAX_FRAME).contains(&capacity) {
        return Err("invalid SQL output capacity");
    }
    let input = serde_json::to_vec(batch).map_err(|_| "invalid SQL batch")?;
    if input.len() > MAX_FRAME {
        return Err("SQL input too large");
    }
    let mut output = vec![0; capacity];
    let written = unsafe {
        ffi(
            input.as_ptr() as u64,
            input.len() as u64,
            output.as_mut_ptr() as u64,
            capacity as u64,
        )
    };
    let len = usize::try_from(written).map_err(|_| "SQL provider failure")?;
    if len > capacity {
        return Err("invalid SQL provider response");
    }
    serde_json::from_slice(&output[..len]).map_err(|_| "invalid SQL provider response")
}
