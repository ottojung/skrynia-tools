use super::*;

impl<E: Executor> Metadata<E> {
    pub fn startup(&self, random: &mut impl Random) -> Result<Option<IssuedGrant>> {
        let mut p = Plan::new(Mode::Read);
        p.add("SELECT id FROM grants WHERE parent IS NULL", vec![]);
        if !p.run(&self.executor)?[0].rows.is_empty() {
            return Ok(None);
        }
        let (id, token) = identity(random)?;
        let mut p = Plan::new(Mode::Write);
        p.require(
            "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM grants)",
            vec![],
            Error::Database,
        );
        scope(&mut p, "*");
        p.change(
            "INSERT INTO grants VALUES(?1,NULL,'*',127,NULL,NULL)",
            vec![cell(&id)],
            D::RandomFailed,
        );
        insert_issuer(&mut p, &id, &token, cell(&token));
        p.run(&self.executor)?;
        Ok(Some(IssuedGrant {
            id,
            issuer_token: token,
            locations: "*".into(),
            operations: Operation::ALL.to_vec(),
            max_bytes: None,
            max_objects: None,
        }))
    }

    pub fn local_root(&self) -> Result<Option<(String, String)>> {
        let mut p = Plan::new(Mode::Read);
        p.add("SELECT g.id,c.root_token FROM grants g JOIN credentials c ON c.id=g.id WHERE g.parent IS NULL AND c.kind='issuer'",vec![]);
        let r = p.run(&self.executor)?;
        match r[0].rows.as_slice() {
            [] => Ok(None),
            [r] => Ok(Some((text(&r[0])?, text(&r[1])?))),
            _ => Err(Error::Database),
        }
    }
}
