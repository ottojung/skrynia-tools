use super::{Error, io};

#[derive(Debug)]
pub enum Failure {
    Metadata(Error),
    Io(io::Error),
}

impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Self::Metadata(e)
    }
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub retired: usize,
    pub scanned: usize,
    pub orphans: usize,
}
