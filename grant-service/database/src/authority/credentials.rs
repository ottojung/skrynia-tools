use super::*;

impl<E: Executor> Metadata<E> {
    pub fn issue(
        &self,
        id: &str,
        issuer: &str,
        random: &mut impl Random,
    ) -> Result<IssuedCredential> {
        let mut p = Plan::new(Mode::Write);
        require_issuer(&mut p, id, &digest(issuer.as_bytes()));
        p.require("SELECT 1 WHERE NOT EXISTS(
            SELECT 1 FROM grant_ancestors a JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id
            WHERE a.descendant=?1 AND EXISTS(SELECT 1 FROM credentials WHERE grant_id=?1 AND kind='user')
            AND (u.bytes+128>g.max_bytes OR u.objects>g.max_objects))",vec![cell(id)],D::QuotaExceeded);
        let (user_id, user_token) = identity(random)?;
        p.change(
            "INSERT INTO credentials VALUES(?1,?2,'user',?3,NULL)",
            vec![
                cell(&user_id),
                cell(id),
                cell(digest(user_token.as_bytes())),
            ],
            D::RandomFailed,
        );
        p.run(&self.executor)?;
        Ok(IssuedCredential {
            grant_id: id.into(),
            user_id,
            user_token,
        })
    }
}
