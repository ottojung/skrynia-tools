use super::*;

/// A file and the row that names it.
pub(super) struct Named {
    pub row: String,
    pub file: Wanted,
}

impl Named {
    pub(super) fn error(&self, e: impl std::fmt::Display) -> Error {
        format!("{}, file {}: {e}", self.row, self.file.version).into()
    }
}
