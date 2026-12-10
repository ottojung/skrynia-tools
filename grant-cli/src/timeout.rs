//! Operator HTTP deadline for large streaming transfers.
use super::args::opt_num;
use std::collections::BTreeMap;

pub fn timeout(a: &BTreeMap<String, String>) -> Result<Option<std::time::Duration>, String> {
    match opt_num(a, "timeout-secs") {
        Ok(Some(0)) => Err("--timeout-secs must be positive".into()),
        Ok(Some(secs)) => Ok(Some(std::time::Duration::from_secs(secs as u64))),
        Ok(None) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}
