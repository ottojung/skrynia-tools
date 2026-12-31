use super::*;

impl State {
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
}
