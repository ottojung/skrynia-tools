//! The database is an operator-selected named FFI, not a kernel syscall.
use crate::{Database, MAX_FRAME};
use libskrynia::EquivalentCall;
use wasmtime::Val;

/// sql_batch(input_ptr, input_len, output_ptr, output_capacity) -> bytes written.
/// All ranges are validated before database effects. A provider failure traps
/// the caller; a committed response is never silently retried.
pub fn sql_batch(database: Database) -> Result<EquivalentCall, String> {
    buffer_call("sql_batch", move |bytes, capacity| {
        database
            .transact(bytes, capacity)
            .map_err(|_| "SQL provider failed; outcome may be unknown".to_owned())
    })
}

pub(crate) fn buffer_call(
    name: &str,
    call: impl Fn(&[u8], usize) -> Result<Vec<u8>, String> + Send + Sync + 'static,
) -> Result<EquivalentCall, String> {
    EquivalentCall::with_context(name, "llll", "l", move |caller, args| {
        let value = |i: usize| {
            usize::try_from(args[i].unwrap_i64() as u64)
                .map_err(|_| "SQL buffer range overflow".to_owned())
        };
        let (input, length, output, capacity) = (value(0)?, value(1)?, value(2)?, value(3)?);
        if length > MAX_FRAME || !(128..=MAX_FRAME).contains(&capacity) {
            return Err("SQL frame limit exceeded".into());
        }
        let memory = caller
            .get_export("memory")
            .and_then(|e| e.into_memory())
            .ok_or("SQL caller requires ordinary exported memory")?;
        let input_end = input
            .checked_add(length)
            .ok_or("SQL input range overflow")?;
        let output_end = output
            .checked_add(capacity)
            .ok_or("SQL output range overflow")?;
        let size = memory.data_size(&*caller);
        if input_end > size || output_end > size {
            return Err("SQL buffer outside caller memory".into());
        }
        let bytes = memory.data(&*caller)[input..input_end].to_vec();
        let response = call(&bytes, capacity)?;
        if response.len() > capacity {
            return Err("provider response overflow".into());
        }
        // The same caller's non-shared memory cannot change during the call.
        memory.data_mut(caller)[output..output + response.len()].copy_from_slice(&response);
        Ok(vec![Val::I64(response.len() as i64)])
    })
}
