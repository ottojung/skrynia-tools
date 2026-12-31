use super::*;

impl<E: Executor> Metadata<E> {
    /// Is this a previously allocated name with no live, staged or retired
    /// reference? This covers a late file creation after an expired
    /// reservation was already reclaimed. Nothing allocates names in this
    /// database's earlier namespaces any more.
    pub fn is_orphan_version(&self, version: &str) -> Result<bool> {
        Ok(!self.orphan_versions(&[version.to_owned()])?.is_empty())
    }

    /// Check a bounded directory scan with one indexed snapshot query.
    pub fn orphan_versions(&self, candidates: &[String]) -> Result<Vec<String>> {
        if candidates.is_empty() {
            return Ok(vec![]);
        }
        limit(candidates.len())?;
        let mut params = Vec::new();
        let mut slots = Vec::new();
        for v in candidates {
            let Some(counter) = counter(v) else {
                continue;
            };
            slots.push(format!("(?{},?{})", params.len() + 1, params.len() + 2));
            params.extend([cell(v), Cell::Integer(counter)]);
        }
        if slots.is_empty() {
            return Ok(vec![]);
        }
        let mut p = Plan::new(Mode::Read);
        p.output_capacity(128 * 1024);
        p.add(
            &format!(
                "WITH candidates(version,counter) AS (VALUES {})
                SELECT c.version FROM candidates c JOIN version_sequence s ON s.singleton=1
                WHERE ((s.namespace=substr(c.version,1,16) AND s.counter>=c.counter)
                    OR EXISTS(SELECT 1 FROM earlier_namespaces WHERE namespace=substr(c.version,1,16)))
                AND NOT EXISTS(SELECT 1 FROM objects WHERE version=c.version)
                AND NOT EXISTS(SELECT 1 FROM publications WHERE version=c.version)
                AND NOT EXISTS(SELECT 1 FROM publication_pending WHERE prior_version=c.version)
                AND NOT EXISTS(SELECT 1 FROM replication_files WHERE version=c.version)
                AND NOT EXISTS(SELECT 1 FROM staged_versions WHERE version=c.version)
                AND NOT EXISTS(SELECT 1 FROM retired_versions WHERE version=c.version)",
                slots.join(",")
            ),
            params,
        );
        let r = p.run(&self.executor)?;
        r[0].rows.iter().map(|row| version_row(row)).collect()
    }
}

fn counter(version: &str) -> Option<i64> {
    let digits = identifier(version).then(|| &version[16..])?;
    i64::from_str_radix(digits, 16).ok().filter(|&n| n > 0)
}
