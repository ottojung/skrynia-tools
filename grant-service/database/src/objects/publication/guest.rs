use super::*;
use skrynia_sqlite_provider::PublicationAction;

impl Metadata<Guest> {
    pub fn publish(&self, token: &str, key: &str, expected: &str) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        require_current(&mut p, key, Some(expected));
        let source_step = p.add("SELECT version FROM objects WHERE key=?1", vec![cell(key)]);
        p.run_publication(key, PublicationAction::Publish { source_step })?;
        Ok(())
    }

    pub fn unpublish(&self, token: &str, key: &str) -> Result<()> {
        if !valid_key(key) {
            return Err(D::InvalidKey.into());
        }
        let mut p = Plan::new(Mode::Read);
        require_key(&mut p, &digest(token.as_bytes()), key, Operation::Publish);
        p.run_publication(key, PublicationAction::Unpublish)?;
        Ok(())
    }
}
