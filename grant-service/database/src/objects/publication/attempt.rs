use super::*;

pub(super) fn add_attempt(p: &mut Plan, key: &str) -> usize {
    p.add(
        "SELECT attempt FROM publication_pending WHERE key=?1",
        vec![cell(key)],
    )
}

impl Metadata<Guest> {
    /// Without a pending record, another call or the host has settled it.
    pub(super) fn finish(
        &self,
        key: &str,
        version: Option<&str>,
        attempt: &[Vec<Cell>],
    ) -> Result<()> {
        match attempt {
            [row] => match row[..] {
                [Cell::Integer(attempt)] => self.settle_publication(key, version, attempt),
                _ => Err(Error::Database),
            },
            _ => Ok(()),
        }
    }
}
