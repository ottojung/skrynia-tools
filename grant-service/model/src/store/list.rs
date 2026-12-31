use super::*;

impl State {
    pub fn list(
        &self,
        token: &str,
        scope: &str,
        limit: usize,
        after: Option<&str>,
    ) -> Result<Page> {
        if !valid_scope(scope) {
            return Err(Error::InvalidLocations);
        }
        if !(1..=1000).contains(&limit) || after.is_some_and(|k| !valid_key(k)) {
            return Err(Error::InvalidPage);
        }
        let g = self.user(token)?;
        if !g.operations.contains(&Operation::List) {
            return Err(Error::ForbiddenOperation);
        }
        if !subset(scope, &g.locations) {
            return Err(Error::OutsideScope);
        }
        let mut keys: Vec<_> = self
            .objects
            .keys()
            .filter(|k| matches(scope, k) && after.is_none_or(|a| k.as_str() > a))
            .take(limit + 1)
            .cloned()
            .collect();
        let next = if keys.len() > limit {
            keys.pop();
            keys.last().cloned()
        } else {
            None
        };
        Ok(Page { keys, next })
    }
}
