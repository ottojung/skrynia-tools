use super::*;

impl<E: Executor> Metadata<E> {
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
}
