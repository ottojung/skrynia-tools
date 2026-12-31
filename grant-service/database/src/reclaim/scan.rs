use super::{Executor, Reclaimer, fs, io};

impl<E: Executor> Reclaimer<E> {
    /// The next names of the version directory, and how many were read.
    pub(super) fn scan(&mut self, batch: usize) -> io::Result<(Vec<String>, usize)> {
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
