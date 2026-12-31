use super::*;

impl State {
    pub(super) fn validate_grants(&self) -> Result<()> {
        let mut hashes = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (id, g) in &self.grants {
            ensure(id == &g.id && identifier(id) && ids.insert(id))?;
            ensure(valid_scope(&g.locations) && unique_ops(&g.operations))?;
            ensure(hash(&g.issuer_hash) && hashes.insert(&g.issuer_hash))?;
            self.ancestors(id)?;
            match &g.parent {
                Some(parent) => {
                    let parent = self.grants.get(parent).ok_or(Error::InvalidState)?;
                    ensure(valid_child(g, parent))?;
                }
                None => ensure(valid_root(g))?,
            }
            for c in &g.credentials {
                ensure(identifier(&c.id) && ids.insert(&c.id))?;
                ensure(hash(&c.hash) && hashes.insert(&c.hash))?;
            }
        }
        Ok(())
    }
}

fn valid_child(g: &Grant, parent: &Grant) -> bool {
    subset(&g.locations, &parent.locations)
        && parent.operations.contains(&Operation::Delegate)
        && g.operations.iter().all(|op| parent.operations.contains(op))
        && matches!((g.max_bytes, g.max_objects), (Some(b), Some(n)) if finite_limits(b, n))
        && g.root_issuer_token.is_none()
}

fn valid_root(g: &Grant) -> bool {
    g.locations == "*"
        && g.operations.len() == Operation::ALL.len()
        && g.max_bytes.is_none()
        && g.max_objects.is_none()
        && g.root_issuer_token
            .as_ref()
            .is_some_and(|t| digest(t.as_bytes()) == g.issuer_hash)
}
