use super::*;
use skrynia_sqlite_provider::PublicationAction;

/// The row asks for the opposite by now.
pub(super) const OVERTAKEN: Error = Error::Push("publication_overtaken");

/// Both answer whether the key is settled now.
impl Metadata<Guest> {
    /// Link whatever the row names now, not what this call recorded.
    pub(super) fn link(&self, key: &str) -> Result<bool> {
        let mut p = Plan::new(Mode::Read);
        p.require(
            "SELECT 1 FROM publications WHERE key=?1",
            vec![cell(key)],
            OVERTAKEN,
        );
        let source_step = p.add(
            "SELECT version FROM publications WHERE key=?1",
            vec![cell(key)],
        );
        let step = add_attempt(&mut p, key);
        let rows = p.run_publication(key, PublicationAction::Publish { source_step })?;
        let version = text(&one(&rows[source_step])?[0])?;
        self.finish(key, Some(&version), &rows[step].rows)
    }

    pub(super) fn unlink(&self, key: &str) -> Result<bool> {
        let mut p = Plan::new(Mode::Read);
        p.require(
            "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM publications WHERE key=?1)",
            vec![cell(key)],
            OVERTAKEN,
        );
        let step = add_attempt(&mut p, key);
        let rows = p.run_publication(key, PublicationAction::Unpublish)?;
        self.finish(key, None, &rows[step].rows)
    }

    /// Without a pending record, another call or the host has settled it.
    fn finish(&self, key: &str, version: Option<&str>, rows: &[Vec<Cell>]) -> Result<bool> {
        attempt(rows)?.map_or(Ok(true), |n| self.settle_publication(key, version, n))
    }
}
