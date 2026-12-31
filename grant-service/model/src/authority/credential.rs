use super::*;

impl State {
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
}
