//! In-process qualification uses the identical shared-RAM buffer contract.
use crate::{Database, shared};
use libskrynia::EquivalentCall;
use wasmtime::Val;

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
        let base = args[0].unwrap_i64() as u64;
        let generation = args[1].unwrap_i64() as u64;
        let length =
            usize::try_from(args[2].unwrap_i64() as u64).map_err(|_| "SQL length overflow")?;
        let capacity =
            usize::try_from(args[3].unwrap_i64() as u64).map_err(|_| "SQL capacity overflow")?;
        let written = shared::call(
            &caller.data().ram,
            base,
            generation,
            length,
            capacity,
            &call,
        )?;
        Ok(vec![Val::I64(written)])
    })
}
