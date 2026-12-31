use crate::scope::hash;
use crate::{
    Error, ObjectMeta, Operation, Page, Result, State, digest, matches, subset, valid_key,
    valid_scope,
};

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
    // The durable adapter serializes the check and persistence of both this
    // metadata and the supplied object bytes. A failed write must not commit
    // the candidate metadata.
    pub fn create(&mut self, token: &str, key: &str, bytes: &[u8]) -> Result<ObjectMeta> {
        self.create_meta(
            token,
            key,
            ObjectMeta {
                bytes: bytes.len() as u64,
                sha256: digest(bytes),
            },
        )
    }
    /// Create from already staged bytes. The adapter must have written and
    /// synced exactly these bytes before committing this metadata.
    pub fn create_meta(&mut self, token: &str, key: &str, meta: ObjectMeta) -> Result<ObjectMeta> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        let g = self.authorize(token, Operation::Create, key)?;
        if self.objects.contains_key(key) {
            return Err(Error::ObjectExists);
        }
        if self.directories.contains(key) || parents(key).any(|p| self.objects.contains_key(p)) {
            return Err(Error::PathConflict);
        }
        let meta = checked(meta)?;
        self.check_write(&g.id, key, meta.bytes)?;
        self.directories.extend(parents(key).map(str::to_owned));
        self.objects.insert(key.into(), meta.clone());
        Ok(meta)
    }
    pub fn modify(
        &mut self,
        token: &str,
        key: &str,
        expected: Option<&str>,
        bytes: &[u8],
    ) -> Result<ObjectMeta> {
        self.modify_meta(
            token,
            key,
            expected,
            ObjectMeta {
                bytes: bytes.len() as u64,
                sha256: digest(bytes),
            },
        )
    }
    /// Replace with already staged bytes. The precondition is still checked
    /// against the authoritative current metadata.
    pub fn modify_meta(
        &mut self,
        token: &str,
        key: &str,
        expected: Option<&str>,
        meta: ObjectMeta,
    ) -> Result<ObjectMeta> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        let g = self.authorize(token, Operation::Modify, key)?;
        self.check_precondition(key, expected)?;
        let meta = checked(meta)?;
        self.check_write(&g.id, key, meta.bytes)?;
        self.objects.insert(key.into(), meta.clone());
        Ok(meta)
    }
    pub fn delete(&mut self, token: &str, key: &str, expected: Option<&str>) -> Result<()> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        self.authorize(token, Operation::Delete, key)?;
        self.check_precondition(key, expected)?;
        self.objects.remove(key);
        Ok(())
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
    /// Publishing is separate from writing. The stored digest pins the selected
    /// version without rereading object bytes. Withdrawal needs no live source.
    pub fn authorize_publication(
        &self,
        token: &str,
        key: &str,
        expected: Option<&str>,
    ) -> Result<()> {
        if !valid_key(key) {
            return Err(Error::InvalidKey);
        }
        self.authorize(token, Operation::Publish, key)?;
        if expected.is_some() {
            self.check_precondition(key, expected)?;
        }
        Ok(())
    }
    pub fn list(
        &self,
        token: &str,
        scope: &str,
        limit: usize,
        after: Option<&str>,
    ) -> Result<Page> {
        if !valid_scope(scope) {
            return Err(Error::InvalidLocations);
        }
        if !(1..=1000).contains(&limit) || after.is_some_and(|k| !valid_key(k)) {
            return Err(Error::InvalidPage);
        }
        let g = self.user(token)?;
        if !g.operations.contains(&Operation::List) {
            return Err(Error::ForbiddenOperation);
        }
        if !subset(scope, &g.locations) {
            return Err(Error::OutsideScope);
        }
        let mut keys: Vec<_> = self
            .objects
            .keys()
            .filter(|k| matches(scope, k) && after.is_none_or(|a| k.as_str() > a))
            .take(limit + 1)
            .cloned()
            .collect();
        let next = if keys.len() > limit {
            keys.pop();
            keys.last().cloned()
        } else {
            None
        };
        Ok(Page { keys, next })
    }
}
