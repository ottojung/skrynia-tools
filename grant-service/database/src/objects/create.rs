use super::*;

impl<E: Executor> Metadata<E> {
    pub fn create(&self, token: &str, key: &str, value: &ObjectVersion) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Write);
        require_key(&mut p, &token, key, Operation::Create);
        require_create_target(&mut p, key);
        if validate_version(value).is_err() {
            return p.deny(&self.executor, D::InvalidState);
        }
        crate::versions::consume(&mut p, &value.version, value.bytes);
        capacity_user(&mut p, &token, value.bytes as i64 + 512, 1);
        for parent in parents(key) {
            p.add(
                "INSERT INTO directories VALUES(?1) ON CONFLICT(key) DO NOTHING",
                vec![cell(parent)],
            );
        }
        p.change(
            "INSERT INTO objects VALUES(?1,?2,?3,?4)",
            vec![
                cell(key),
                Cell::Integer(value.bytes as i64),
                cell(&value.sha256),
                cell(&value.version),
            ],
            D::ObjectExists,
        );
        enqueue(&mut p, key, 1);
        p.run(&self.executor)?;
        Ok(())
    }
}
