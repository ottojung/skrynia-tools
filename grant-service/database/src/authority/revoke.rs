use super::*;

impl<E: Executor> Metadata<E> {
    pub fn revoke_user(&self, id: &str, issuer: &str, user_id: &str) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        require_issuer(&mut p, id, &digest(issuer.as_bytes()));
        p.change(
            "DELETE FROM credentials WHERE grant_id=?1 AND kind='user' AND id=?2",
            vec![cell(id), cell(user_id)],
            D::CredentialMissing,
        );
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn revoke_grant(&self, id: &str, issuer: &str) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        require_issuer(&mut p, id, &digest(issuer.as_bytes()));
        p.change(
            "DELETE FROM grants WHERE id=?1",
            vec![cell(id)],
            D::GrantMissing,
        );
        p.add("DELETE FROM scope_usage WHERE NOT EXISTS(SELECT 1 FROM grants WHERE grants.scope=scope_usage.scope)",vec![]);
        p.run(&self.executor)?;
        Ok(())
    }
}
