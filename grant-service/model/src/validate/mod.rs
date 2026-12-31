use crate::{Error, Grant, Operation, Result, State, digest, finite_limits, hash, identifier};
use crate::{parents, subset, unique_ops, valid_key, valid_scope};
use std::collections::BTreeSet;

mod grant;
mod object;

/// Any violation makes the whole state invalid; the first one found wins.
fn ensure(valid: bool) -> Result<()> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidState)
    }
}

impl State {
    pub fn validate(&self) -> Result<()> {
        let roots = self.grants.values().filter(|g| g.parent.is_none()).count();
        ensure(roots == usize::from(!self.grants.is_empty()))?;
        self.validate_grants()?;
        self.validate_objects()?;
        ensure(
            self.subscriptions
                .values()
                .all(|g| self.grants.contains_key(g)),
        )
    }
}
