use super::*;

impl<E: Executor> Metadata<E> {
    pub fn modify(
        &self,
        token: &str,
        key: &str,
        expected: Option<&str>,
        value: &ObjectVersion,
    ) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &token, key, Operation::Modify);
        require_current(&mut p, key, expected);
        if validate_version(value).is_err() {
            return p.deny(&self.executor, D::InvalidState);
        }
        crate::versions::consume(&mut p, &value.version, value.bytes);
        p.require("SELECT 1 WHERE NOT EXISTS(
            SELECT 1 FROM credentials c JOIN grant_ancestors a ON a.descendant=c.grant_id
            JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id
            WHERE c.kind='user' AND c.hash=?1
            AND (u.bytes+?3-(SELECT bytes FROM objects WHERE key=?2)>g.max_bytes OR u.objects>g.max_objects))",
            vec![cell(&token),cell(key),Cell::Integer(value.bytes as i64)],D::QuotaExceeded);
        p.change(
            "UPDATE objects SET bytes=?2,sha256=?3,version=?4 WHERE key=?1",
            vec![
                cell(key),
                Cell::Integer(value.bytes as i64),
                cell(&value.sha256),
                cell(&value.version),
            ],
            D::ObjectMissing,
        );
        enqueue(&mut p, key, 2);
        p.run(&self.executor)?;
        Ok(())
    }
}
