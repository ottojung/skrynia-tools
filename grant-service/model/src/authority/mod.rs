use crate::{Credential, Error, Grant, GrantSpec, GrantView, IssuedCredential, IssuedGrant};
use crate::{Operation, Random, Result, State, digest, matches, subset, valid_scope};
use std::collections::BTreeSet;

mod create;
mod credential;
mod lookup;
mod revoke;
mod tree;
const SAFE_MAX: u64 = 9_007_199_254_740_991;
pub(crate) fn unique_ops(ops: &[Operation]) -> bool {
    ops.iter().enumerate().all(|(i, op)| !ops[..i].contains(op))
}

pub(crate) fn finite_limits(bytes: u64, objects: u64) -> bool {
    // The contract allows any positive safe integer; a grant may start
    // above its own quota. Only charged operations must fit the budget.
    (1..=SAFE_MAX).contains(&bytes) && (1..=SAFE_MAX).contains(&objects)
}
