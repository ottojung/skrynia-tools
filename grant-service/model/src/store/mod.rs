use crate::{Error, ObjectMeta, Operation, Page, Result, State, digest, hash, matches};
use crate::{subset, valid_key, valid_scope};

mod create;
mod list;
mod modify;
mod remove;
pub(crate) fn parents(key: &str) -> impl Iterator<Item = &str> {
    key.match_indices('/').map(move |(i, _)| &key[..i])
}

fn checked(meta: ObjectMeta) -> Result<ObjectMeta> {
    if !hash(&meta.sha256) {
        return Err(Error::InvalidState);
    }
    Ok(meta)
}

impl State {
    pub fn get(&self, key: &str) -> Result<&ObjectMeta> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        self.objects.get(key).ok_or(Error::ObjectMissing)
    }

    fn check_precondition(&self, key: &str, expected: Option<&str>) -> Result<()> {
        if expected.is_some_and(|h| !hash(h)) {
            return Err(Error::InvalidPrecondition);
        }
        let current = self.objects.get(key).ok_or(Error::ObjectMissing)?;
        if expected.is_some_and(|h| h != current.sha256) {
            return Err(Error::ContentMismatch);
        }
        Ok(())
    }
}
