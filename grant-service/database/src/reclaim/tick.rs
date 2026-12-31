use super::file::remove_regular;
use super::{Executor, Failure, File, Reclaimer, Report, fs, io};

impl<E: Executor> Reclaimer<E> {
    /// Each tick expires, retires and scans at most batch names in each
    /// phase. A directory iterator is retained between ticks; repeatedly
    /// scanning only the first page would starve later orphans.
    pub fn tick(&mut self, now: u64, batch: usize) -> Result<Report, Failure> {
        self.metadata.expire_versions(now, batch)?;
        let retired = self.metadata.retired_versions(batch)?;
        for name in &retired {
            remove_regular(&self.dir, name)?;
        }
        if !retired.is_empty() {
            // Even an already-missing name must be covered by directory
            // sync before forgetting the retirement record.
            File::open(&self.dir)?.sync_all()?;
            self.metadata.acknowledge_retired_batch(&retired)?;
        }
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
            retired: retired.len(),
            scanned,
            orphans,
        })
    }

    fn scan(&mut self, batch: usize) -> io::Result<(Vec<String>, usize)> {
        let mut scan = match self.scan.take() {
            Some(scan) => scan,
            None => fs::read_dir(&self.dir)?,
        };
        let mut candidates = Vec::new();
        for scanned in 0..batch {
            let Some(entry) = scan.next() else {
                return Ok((candidates, scanned));
            };
            candidates.extend(entry?.file_name().into_string().ok());
        }
        self.scan = Some(scan);
        Ok((candidates, batch))
    }
}
