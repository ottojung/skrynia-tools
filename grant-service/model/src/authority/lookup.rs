use super::*;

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

    pub(super) fn issuer(&self, id: &str, token: &str) -> Result<&Grant> {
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

    pub fn inspect(&self, id: &str, token: &str) -> Result<GrantView> {
        let g = self.user(token)?;
        if g.id != id {
            return Err(Error::InvalidUserToken);
        }
        Ok(g.view(self.usage(id, None)?))
    }
}
