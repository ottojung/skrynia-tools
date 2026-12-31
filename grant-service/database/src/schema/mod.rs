use super::*;

pub mod tracking;
impl<E: Executor> Metadata<E> {
    /// Only for an empty operator-provisioned database. Not a migration or
    /// a compatibility reader. Schema installation is one transaction.
    pub fn initialize(&self) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        for sql in include_str!("schema.sql").split("-- statement") {
            p.add(sql, vec![]);
        }
        for sql in tracking::triggers() {
            p.add(&sql, vec![]);
        }
        p.run(&self.executor)?;
        Ok(())
    }
}
