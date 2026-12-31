use super::*;

impl State {
    pub(crate) fn ancestors(&self, id: &str) -> Result<Vec<&Grant>> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        let mut next = Some(id);
        while let Some(id) = next {
            let g = self.grants.get(id).ok_or(Error::InvalidState)?;
            if !seen.insert(id) {
                return Err(Error::InvalidState);
            }
            out.push(g);
            next = g.parent.as_deref();
        }
        Ok(out)
    }

    pub(crate) fn descendants(&self, id: &str) -> Result<Vec<&Grant>> {
        if !self.grants.contains_key(id) {
            return Err(Error::GrantMissing);
        }
        let mut out = Vec::new();
        for g in self.grants.values() {
            if self.ancestors(&g.id)?.iter().any(|p| p.id == id) {
                out.push(g);
            }
        }
        Ok(out)
    }
}
