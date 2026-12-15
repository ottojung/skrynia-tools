use super::Failure;
use crate::{Reply, Rows};
use rusqlite::Transaction;

fn encode(reply: &Reply, cap: usize) -> Result<Vec<u8>, Failure> {
    let bytes = serde_json::to_vec(reply).map_err(|_| Failure::Frame)?;
    if bytes.len() > cap {
        return Err(Failure::Frame);
    }
    Ok(bytes)
}
pub(super) fn rejected(step: usize, code: &str, cap: usize) -> Result<Vec<u8>, Failure> {
    encode(
        &Reply::Rejected {
            step,
            code: code.into(),
        },
        cap,
    )
}
pub(super) fn commit(
    tx: Transaction<'_>,
    results: Vec<Rows>,
    steps: usize,
    capacity: usize,
) -> Result<Vec<u8>, Failure> {
    let bytes = match encode(&Reply::Committed { results }, capacity) {
        Ok(bytes) => bytes,
        Err(_) => {
            tx.rollback()?;
            return rejected(steps, "result_too_large", capacity);
        }
    };
    tx.commit()?;
    Ok(bytes)
}
