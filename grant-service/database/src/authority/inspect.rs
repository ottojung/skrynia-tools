use super::*;

impl<E: Executor> Metadata<E> {
    pub fn inspect(&self, id: &str, token: &str) -> Result<GrantView> {
        let mut p = Plan::new(Mode::Read);
        p.require(
            &format!("SELECT 1 {USER} AND g.id=?2"),
            vec![cell(digest(token.as_bytes())), cell(id)],
            D::InvalidUserToken,
        );
        let i = p.add(
            "SELECT g.id,g.parent,g.scope,g.operations,g.max_bytes,g.max_objects,
            (SELECT count(*) FROM credentials WHERE grant_id=g.id AND kind='user'),u.bytes,u.objects
            FROM grants g JOIN grant_usage u ON u.id=g.id WHERE g.id=?1",
            vec![cell(id)],
        );
        let r = p.run(&self.executor)?;
        let row = one(&r[i])?;
        Ok(GrantView {
            id: text(&row[0])?,
            parent: optional_text(&row[1])?,
            locations: text(&row[2])?,
            operations: operations(number(&row[3])? as i64)?,
            max_bytes: optional_number(&row[4])?,
            max_objects: optional_number(&row[5])?,
            user_count: usize::try_from(number(&row[6])?).map_err(|_| Error::Database)?,
            usage: Usage {
                bytes: number(&row[7])?,
                objects: number(&row[8])?,
            },
        })
    }
}
