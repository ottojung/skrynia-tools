use super::*;
use skrynia_sqlite_provider::PublicationAction;

const WITHDRAWN: Error = Error::Push("publication_withdrawn");

impl Metadata<Guest> {
    pub fn publish(&self, token: &str, key: &str, expected: &str) -> Result<()> {
        self.begin_publish(token, key, expected)?;
        let mut p = Plan::new(Mode::Read);
        // Link whatever the row names now, not what this call recorded.
        p.require(
            "SELECT 1 FROM publications WHERE key=?1",
            vec![cell(key)],
            WITHDRAWN,
        );
        let source_step = p.add(
            "SELECT version FROM publications WHERE key=?1",
            vec![cell(key)],
        );
        match p.run_publication(key, PublicationAction::Publish { source_step }) {
            Ok(rows) => {
                let version = text(&one(&rows[source_step])?[0])?;
                self.settle_publication(key, Some(&version))
            }
            // There was no version to refuse. By now there may be another.
            Err(WITHDRAWN) => Err(REFUSED),
            Err(Error::Push(e)) => {
                if let Some(v) = self.publication(key)? {
                    self.refuse_publication(key, &v.version)?;
                }
                Err(Error::Push(e))
            }
            Err(e) => Err(e),
        }
    }

    pub fn unpublish(&self, token: &str, key: &str) -> Result<()> {
        self.begin_unpublish(token, key)?;
        let mut p = Plan::new(Mode::Read);
        p.require(
            "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM publications WHERE key=?1)",
            vec![cell(key)],
            REFUSED,
        );
        p.run_publication(key, PublicationAction::Unpublish)?;
        self.settle_publication(key, None)
    }
}
