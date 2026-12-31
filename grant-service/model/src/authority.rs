use crate::scope::{hash, identifier};
use crate::{
    Credential, Error, Grant, GrantSpec, GrantView, IssuedCredential, IssuedGrant, Operation,
    Random, Result, State, digest, matches, subset, valid_scope,
};
use std::collections::BTreeSet;

const SAFE_MAX: u64 = 9_007_199_254_740_991;

fn unique_ops(ops: &[Operation]) -> bool {
    ops.iter().enumerate().all(|(i, op)| !ops[..i].contains(op))
}
fn finite_limits(bytes: u64, objects: u64) -> bool {
    // The contract allows any positive safe integer; a grant may start
    // above its own quota. Only charged operations must fit the budget.
    (1..=SAFE_MAX).contains(&bytes) && (1..=SAFE_MAX).contains(&objects)
}

impl State {
    pub(crate) fn user(&self, token: &str) -> Result<&Grant> {
        let h = digest(token.as_bytes());
        self.grants
            .values()
            .find(|g| g.credentials.iter().any(|c| c.hash == h))
            .ok_or(Error::InvalidUserToken)
    }
    pub fn user_grant_id(&self, token: &str) -> Result<String> {
        Ok(self.user(token)?.id.clone())
    }
    fn issuer(&self, id: &str, token: &str) -> Result<&Grant> {
        let g = self.grants.get(id).ok_or(Error::GrantMissing)?;
        if g.issuer_hash != digest(token.as_bytes()) {
            return Err(Error::InvalidIssuerToken);
        }
        Ok(g)
    }
    pub(crate) fn authorize(&self, token: &str, op: Operation, key: &str) -> Result<&Grant> {
        let g = self.user(token)?;
        if !g.operations.contains(&op) {
            return Err(Error::ForbiddenOperation);
        }
        if !matches(&g.locations, key) {
            return Err(Error::OutsideScope);
        }
        Ok(g)
    }
    pub(crate) fn new_credential(&self, random: &mut impl Random) -> Result<(String, String)> {
        let mut id = [0; 16];
        let mut token = [0; 32];
        random.fill(&mut id)?;
        random.fill(&mut token)?;
        let id = hex::encode(id);
        let token = hex::encode(token);
        let h = digest(token.as_bytes());
        if self.grants.contains_key(&id)
            || self.grants.values().any(|g| {
                g.issuer_hash == h || g.credentials.iter().any(|c| c.id == id || c.hash == h)
            })
        {
            return Err(Error::RandomFailed);
        }
        Ok((id, token))
    }
    pub(crate) fn ancestors(&self, id: &str) -> Result<Vec<&Grant>> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        let mut next = Some(id);
        while let Some(id) = next {
            let g = self.grants.get(id).ok_or(Error::InvalidState)?;
            if !seen.insert(id) {
                return Err(Error::InvalidState);
            }
            out.push(g);
            next = g.parent.as_deref();
        }
        Ok(out)
    }
    pub(crate) fn descendants(&self, id: &str) -> Result<Vec<&Grant>> {
        if !self.grants.contains_key(id) {
            return Err(Error::GrantMissing);
        }
        let mut out = Vec::new();
        for g in self.grants.values() {
            if self.ancestors(&g.id)?.iter().any(|p| p.id == id) {
                out.push(g);
            }
        }
        Ok(out)
    }
    pub fn create_grant(
        &mut self,
        token: &str,
        spec: GrantSpec,
        random: &mut impl Random,
    ) -> Result<IssuedGrant> {
        let parent = self.user(token)?;
        if !parent.operations.contains(&Operation::Delegate) {
            return Err(Error::ForbiddenOperation);
        }
        let locations = spec.locations;
        if !valid_scope(&locations) {
            return Err(Error::InvalidLocations);
        }
        if !subset(&locations, &parent.locations) {
            return Err(Error::OutsideScope);
        }
        let operations = spec.operations;
        if !unique_ops(&operations) {
            return Err(Error::InvalidOperations);
        }
        if operations.iter().any(|op| !parent.operations.contains(op)) {
            return Err(Error::ForbiddenOperation);
        }
        if !finite_limits(spec.max_bytes, spec.max_objects) {
            return Err(Error::InvalidLimits);
        }
        self.check_capacity(&parent.id, 2048, 0)?;
        let (id, issuer) = self.new_credential(random)?;
        let g = Grant {
            id: id.clone(),
            parent: Some(parent.id.clone()),
            locations,
            operations,
            max_bytes: Some(spec.max_bytes),
            max_objects: Some(spec.max_objects),
            issuer_hash: digest(issuer.as_bytes()),
            root_issuer_token: None,
            credentials: Vec::new(),
        };
        let reply = g.issued(issuer);
        self.grants.insert(id, g);
        Ok(reply)
    }
    pub fn issue_credential(
        &mut self,
        grant_id: &str,
        issuer: &str,
        random: &mut impl Random,
    ) -> Result<IssuedCredential> {
        let g = self.issuer(grant_id, issuer)?;
        if !g.credentials.is_empty() {
            self.check_capacity(grant_id, 128, 0)?;
        }
        let (id, token) = self.new_credential(random)?;
        self.grants
            .get_mut(grant_id)
            .unwrap()
            .credentials
            .push(Credential {
                id: id.clone(),
                hash: digest(token.as_bytes()),
            });
        Ok(IssuedCredential {
            grant_id: grant_id.into(),
            user_id: id,
            user_token: token,
        })
    }
    pub fn revoke_credential(
        &mut self,
        grant_id: &str,
        issuer: &str,
        credential_id: &str,
    ) -> Result<()> {
        self.issuer(grant_id, issuer)?;
        let credentials = &mut self.grants.get_mut(grant_id).unwrap().credentials;
        let index = credentials
            .iter()
            .position(|c| c.id == credential_id)
            .ok_or(Error::CredentialMissing)?;
        credentials.remove(index);
        Ok(())
    }
    pub fn inspect(&self, id: &str, token: &str) -> Result<GrantView> {
        let g = self.user(token)?;
        if g.id != id {
            return Err(Error::InvalidUserToken);
        }
        Ok(g.view(self.usage(id, None)?))
    }
    // Returns the affected subscription IDs for the durable push adapter.
    // Object bytes and metadata must remain unchanged.
    pub fn revoke_grant(&mut self, id: &str, issuer: &str) -> Result<Vec<String>> {
        self.issuer(id, issuer)?;
        let ids: BTreeSet<String> = self.descendants(id)?.iter().map(|g| g.id.clone()).collect();
        let obsolete: Vec<_> = self
            .subscriptions
            .iter()
            .filter(|(_, g)| ids.contains(*g))
            .map(|(s, _)| s.clone())
            .collect();
        for s in &obsolete {
            self.subscriptions.remove(s);
        }
        self.grants.retain(|id, _| !ids.contains(id));
        Ok(obsolete)
    }
    pub fn validate(&self) -> Result<()> {
        let roots: Vec<_> = self
            .grants
            .values()
            .filter(|g| g.parent.is_none())
            .collect();
        if roots.len() != usize::from(!self.grants.is_empty()) {
            return Err(Error::InvalidState);
        }
        let mut hashes = BTreeSet::new();
        let mut ids = BTreeSet::new();
        for (id, g) in &self.grants {
            if id != &g.id
                || !identifier(id)
                || !ids.insert(id)
                || !valid_scope(&g.locations)
                || !unique_ops(&g.operations)
                || !hash(&g.issuer_hash)
                || !hashes.insert(&g.issuer_hash)
            {
                return Err(Error::InvalidState);
            }
            self.ancestors(id)?;
            if let Some(parent) = &g.parent {
                let p = self.grants.get(parent).ok_or(Error::InvalidState)?;
                if !subset(&g.locations, &p.locations)
                    || !p.operations.contains(&Operation::Delegate)
                    || g.operations.iter().any(|op| !p.operations.contains(op))
                    || !matches!((g.max_bytes,g.max_objects),(Some(b),Some(n)) if finite_limits(b,n))
                    || g.root_issuer_token.is_some()
                {
                    return Err(Error::InvalidState);
                }
            } else if g.locations != "*"
                || g.operations.len() != Operation::ALL.len()
                || g.max_bytes.is_some()
                || g.max_objects.is_some()
                || !g
                    .root_issuer_token
                    .as_ref()
                    .is_some_and(|t| digest(t.as_bytes()) == g.issuer_hash)
            {
                return Err(Error::InvalidState);
            }
            for c in &g.credentials {
                if !identifier(&c.id)
                    || !ids.insert(&c.id)
                    || !hash(&c.hash)
                    || !hashes.insert(&c.hash)
                {
                    return Err(Error::InvalidState);
                }
            }
        }
        for d in &self.directories {
            if !crate::valid_key(d)
                || self.objects.contains_key(d)
                || crate::store::parents(d).any(|p| !self.directories.contains(p))
            {
                return Err(Error::InvalidState);
            }
        }
        for (k, o) in &self.objects {
            if !crate::valid_key(k)
                || !hash(&o.sha256)
                || crate::store::parents(k).any(|p| !self.directories.contains(p))
            {
                return Err(Error::InvalidState);
            }
        }
        if self
            .subscriptions
            .values()
            .any(|g| !self.grants.contains_key(g))
        {
            return Err(Error::InvalidState);
        }
        Ok(())
    }
}
