use super::file::remove_regular;
use super::{Executor, Failure, File, Reclaimer, Report};

impl<E: Executor> Reclaimer<E> {
    /// Expire uploads and delete retired files, without the orphan scan.
    /// A hold is the oldest checkpoint that a replica is still fetching;
    /// files it may name stay on disk.
    pub fn retire(&self, now: u64, batch: usize, hold: Option<i64>) -> Result<usize, Failure> {
        self.metadata.expire_versions(now, batch)?;
        let retired = self.metadata.retired_before(batch, hold)?;
        for name in &retired {
            remove_regular(&self.dir, name)?;
        }
        if !retired.is_empty() {
            // Even an already-missing name must be covered by directory
            // sync before forgetting the retirement record.
            File::open(&self.dir)?.sync_all()?;
            self.metadata.acknowledge_retired_batch(&retired)?;
        }
        Ok(retired.len())
    }

    /// Each tick expires, retires and scans at most batch names in each
    /// phase. A directory iterator is retained between ticks; repeatedly
    /// scanning only the first page would starve later orphans.
    pub fn tick(&mut self, now: u64, batch: usize, hold: Option<i64>) -> Result<Report, Failure> {
        let retired = self.retire(now, batch, hold)?;
        let (candidates, scanned) = self.scan(batch)?;
        let mut orphans = 0;
        for name in &self.metadata.orphan_versions(&candidates)? {
            // Names proved unreferenced cannot become live later because
            // allocation is monotonic. A racing late creator is fenced.
            orphans += usize::from(remove_regular(&self.dir, name)?);
        }
        if orphans != 0 {
            File::open(&self.dir)?.sync_all()?;
        }
        Ok(Report {
            retired,
            scanned,
            orphans,
        })
    }
}
