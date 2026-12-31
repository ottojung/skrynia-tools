use super::*;

impl<E: Executor> Metadata<E> {
    pub fn list(
        &self,
        token: &str,
        scope: &str,
        limit: usize,
        after: Option<&str>,
    ) -> Result<Page> {
        if !valid_scope(scope) {
            return Err(D::InvalidLocations.into());
        }
        if !(1..=1000).contains(&limit) || after.is_some_and(|a| !valid_key(a)) {
            return Err(D::InvalidPage.into());
        }
        let token = digest(token.as_bytes());
        let mut p = Plan::new(Mode::Read);
        p.output_capacity((limit + 1) * 512 + 4096);
        require_user(&mut p, &token, Operation::List);
        require_scope(&mut p, &token, scope);
        let (low, high) = range(scope);
        let i = p.add(
            "SELECT key FROM objects WHERE key>=?1 AND key<?2 AND key>?3 ORDER BY key LIMIT ?4",
            vec![
                cell(low),
                cell(high),
                cell(after.unwrap_or("")),
                Cell::Integer((limit + 1) as i64),
            ],
        );
        let r = p.run(&self.executor)?;
        let mut keys = r[i]
            .rows
            .iter()
            .map(|r| text(&r[0]))
            .collect::<Result<Vec<_>>>()?;
        let next = if keys.len() > limit {
            keys.pop();
            keys.last().cloned()
        } else {
            None
        };
        Ok(Page { keys, next })
    }
}
