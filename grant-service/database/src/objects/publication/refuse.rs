use super::*;

const FAILED: &str = "EXISTS(SELECT 1 FROM publication_pending n JOIN publications b ON b.key=n.key
            WHERE n.key=?1 AND n.revert=1 AND b.version=?2 AND n.prior_version IS NOT ?2)";
impl<E: Executor> Metadata<E> {
    /// The provider definitively refused this version. Return to the prior
    /// publication. The pending record stays, so the host checks
    /// the link, but that publication is not to be undone.
    pub fn refuse_publication(&self, key: &str, version: &str) -> Result<()> {
        let mut p = Plan::new(Mode::Write);
        p.add(
            &format!(
                "UPDATE publications SET (bytes,sha256,version)=
                (SELECT prior_bytes,prior_sha256,prior_version FROM publication_pending WHERE key=?1)
                WHERE key=?1 AND {FAILED}
                AND (SELECT prior_version FROM publication_pending WHERE key=?1) IS NOT NULL"
            ),
            vec![cell(key), cell(version)],
        );
        p.add(
            &format!("DELETE FROM publications WHERE key=?1 AND {FAILED}"),
            vec![cell(key), cell(version)],
        );
        p.add(
            "UPDATE publication_pending SET revert=0,prior_bytes=NULL,prior_sha256=NULL,prior_version=NULL
            WHERE key=?1 AND revert=1 AND prior_version IS (SELECT version FROM publications WHERE key=?1)",
            vec![cell(key)],
        );
        retire(&mut p, version);
        p.run(&self.executor)?;
        Ok(())
    }
}
