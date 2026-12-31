//! Private version lifecycle. The database allocates non-reused names,
//! fences abandoned uploads and records reclamation work. No filesystem
//! effect is performed inside a SQLite transaction.
use super::*;

pub const UPLOAD_LEASE_MS: u64 = 300_000;
pub const UPLOAD_RENEW_MS: u64 = 30_000;
pub const DEFAULT_STAGE_BYTES: u64 = 20_000_000_000;
pub const DEFAULT_STAGE_UPLOADS: u64 = 1024;
pub const MAX_OBJECT_BYTES: u64 = 10_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StagingBudget {
    pub max_bytes: u64,
    pub max_uploads: u64,
    pub bytes: u64,
    pub uploads: u64,
}

fn lease(now: u64) -> Result<Cell> {
    Ok(Cell::Integer(
        i64::try_from(now.checked_add(UPLOAD_LEASE_MS).ok_or(Error::Database)?)
            .map_err(|_| Error::Database)?,
    ))
}
fn limit(n: usize) -> Result<Cell> {
    if !(1..=1000).contains(&n) {
        return Err(Error::Database);
    }
    Ok(Cell::Integer(n as i64))
}
fn version_row(row: &[Cell]) -> Result<String> {
    let [v] = row else {
        return Err(Error::Database);
    };
    let v = text(v)?;
    if !identifier(&v) {
        return Err(Error::Database);
    }
    Ok(v)
}

impl<E: Executor> Metadata<E> {
    /// Operator configuration, not a public grant operation. Lowering a limit
    /// below current usage fails rather than silently evicting active uploads.
    pub fn configure_staging(&self, max_bytes: u64, max_uploads: u64) -> Result<()> {
        if !finite(max_bytes) || !(1..=1_000_000).contains(&max_uploads) {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Write);
        p.change(
            "UPDATE staging_budget SET max_bytes=?1,max_uploads=?2 WHERE singleton=1 AND bytes<=?1 AND uploads<=?2",
            vec![Cell::Integer(max_bytes as i64),Cell::Integer(max_uploads as i64)],
            Error::Busy,
        );
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn staging_budget(&self) -> Result<StagingBudget> {
        let mut p = Plan::new(Mode::Read);
        p.add(
            "SELECT max_bytes,max_uploads,bytes,uploads FROM staging_budget WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[0].rows.as_slice() else {
            return Err(Error::Database);
        };
        let [max_bytes, max_uploads, bytes, uploads] = row.as_slice() else {
            return Err(Error::Database);
        };
        Ok(StagingBudget {
            max_bytes: number(max_bytes)?,
            max_uploads: number(max_uploads)?,
            bytes: number(bytes)?,
            uploads: number(uploads)?,
        })
    }

    /// Reserve an immutable name before creating its file. The database
    /// namespace and strictly increasing counter prevent delayed collectors
    /// or readers from ever acting on a reused name.
    pub fn reserve_version(&self, now: u64) -> Result<String> {
        let mut p = Plan::new(Mode::Write);
        p.require(
            "SELECT 1 FROM staging_budget WHERE singleton=1 AND uploads<max_uploads",
            vec![],
            Error::Busy,
        );
        p.change(
            "UPDATE version_sequence SET counter=counter+1 WHERE singleton=1",
            vec![],
            Error::Database,
        );
        p.change(
            "INSERT INTO staged_versions(version,lease_until) SELECT namespace||printf('%016x',counter),?1 FROM version_sequence WHERE singleton=1",
            vec![lease(now)?],
            Error::Database,
        );
        let i = p.add(
            "SELECT namespace||printf('%016x',counter) FROM version_sequence WHERE singleton=1",
            vec![],
        );
        let r = p.run(&self.executor)?;
        let [row] = r[i].rows.as_slice() else {
            return Err(Error::Database);
        };
        version_row(row)
    }

    /// The collector may have expired a stalled upload. An expired name
    /// cannot be revived after its staging row is removed.
    pub fn renew_version(&self, version: &str, now: u64) -> Result<()> {
        if !identifier(version) {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Write);
        p.change(
            "UPDATE staged_versions SET lease_until=max(lease_until,?2) WHERE version=?1",
            vec![cell(version), lease(now)?],
            Error::Busy,
        );
        p.run_staging_update(&self.executor)?;
        Ok(())
    }

    /// Charge a byte range before writing it. Reservations only grow. Both
    /// active stages and unacknowledged abandoned stages count against the
    /// budget. This bounds tracked staging, not filesystem allocation of
    /// unlinked open descriptors or published/committed versions.
    pub fn reserve_upload_bytes(&self, version: &str, now: u64, bytes: u64) -> Result<()> {
        if !identifier(version) || bytes > MAX_OBJECT_BYTES {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Write);
        p.require(
            "SELECT 1 FROM staged_versions WHERE version=?1",
            vec![cell(version)],
            Error::Busy,
        );
        p.require(
            "SELECT 1 FROM staging_budget b JOIN staged_versions s ON s.version=?1 WHERE b.singleton=1 AND b.bytes+max(0,?2-s.reserved_bytes)<=b.max_bytes",
            vec![cell(version),Cell::Integer(bytes as i64)],Error::Busy,
        );
        p.change(
            "UPDATE staged_versions SET reserved_bytes=max(reserved_bytes,?2),lease_until=max(lease_until,?3) WHERE version=?1",
            vec![cell(version),Cell::Integer(bytes as i64),lease(now)?],Error::Busy,
        );
        p.run_staging_update(&self.executor)?;
        Ok(())
    }

    /// Atomically turn an abandoned staging row into reclamation work.
    /// Idempotent if already expired, reclaimed or committed.
    pub fn abandon_version(&self, version: &str) -> Result<()> {
        if !identifier(version) {
            return Err(Error::Database);
        }
        let mut p = Plan::new(Mode::Write);
        p.add(
            "INSERT INTO retired_versions(version,staging_bytes) SELECT version,reserved_bytes FROM staged_versions WHERE version=?1",
            vec![cell(version)],
        );
        p.add(
            "DELETE FROM staged_versions WHERE version=?1",
            vec![cell(version)],
        );
        p.run(&self.executor)?;
        Ok(())
    }

    /// Move a bounded set of expired stages into the retired queue. A
    /// concurrent upload either commits first or loses its staging row;
    /// it can never publish a version whose reservation was reclaimed.
    pub fn expire_versions(&self, now: u64, batch: usize) -> Result<()> {
        let params = vec![
            Cell::Integer(i64::try_from(now).map_err(|_| Error::Database)?),
            limit(batch)?,
        ];
        const SELECT: &str = "SELECT version FROM staged_versions WHERE lease_until<=?1 ORDER BY lease_until,version LIMIT ?2";
        let mut p = Plan::new(Mode::Write);
        p.add(
            &format!("INSERT INTO retired_versions(version,staging_bytes) SELECT version,reserved_bytes FROM staged_versions WHERE version IN ({SELECT})"),
            params.clone(),
        );
        p.add(
            &format!("DELETE FROM staged_versions WHERE version IN ({SELECT})"),
            params,
        );
        p.run(&self.executor)?;
        Ok(())
    }

    pub fn retired_versions(&self, batch: usize) -> Result<Vec<String>> {
        let mut p = Plan::new(Mode::Read);
        p.output_capacity(128 * 1024);
        p.add(
            "SELECT version FROM retired_versions ORDER BY version LIMIT ?1",
            vec![limit(batch)?],
        );
        let r = p.run(&self.executor)?;
        r[0].rows.iter().map(|row| version_row(row)).collect()
    }

    /// Call only after unlink and directory sync. Old names are never
    /// allocated again, so delayed/repeated collectors are harmless.
    pub fn acknowledge_retired(&self, version: &str) -> Result<()> {
        self.acknowledge_retired_batch(&[version.to_owned()])
    }

    pub fn acknowledge_retired_batch(&self, versions: &[String]) -> Result<()> {
        if versions.is_empty() {
            return Ok(());
        }
        limit(versions.len())?;
        if versions.iter().any(|v| !identifier(v)) {
            return Err(Error::Database);
        }
        let slots = (1..=versions.len())
            .map(|n| format!("?{n}"))
            .collect::<Vec<_>>()
            .join(",");
        let mut p = Plan::new(Mode::Write);
        p.add(
            &format!("DELETE FROM retired_versions WHERE version IN ({slots})"),
            versions.iter().map(cell).collect(),
        );
        p.run(&self.executor)?;
        Ok(())
    }

    /// Is this a previously allocated name in this database's namespace
    /// with no live, staged or retired reference? This covers a late file
    /// creation after an expired reservation was already reclaimed.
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
            if !identifier(v) {
                continue;
            }
            let Ok(counter) = i64::from_str_radix(&v[16..], 16) else {
                continue;
            };
            if counter <= 0 {
                continue;
            }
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
                WHERE s.namespace=substr(c.version,1,16) AND s.counter>=c.counter
                AND NOT EXISTS(SELECT 1 FROM objects WHERE version=c.version)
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

/// Consume the reservation inside the final object transaction. Rollback
/// preserves it; a collector that wins first prevents the write.
pub(crate) fn consume(p: &mut Plan, version: &str, bytes: u64) {
    p.change(
        "DELETE FROM staged_versions WHERE version=?1 AND reserved_bytes>=?2",
        vec![cell(version), Cell::Integer(bytes as i64)],
        Error::Busy,
    );
}
