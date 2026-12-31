use super::*;

/// A committed metadata row selects an immutable private file by version.
/// The caller must durably stage that file before submitting a write batch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectVersion {
    pub bytes: u64,
    pub sha256: String,
    pub version: String,
}

pub(super) fn validate_version(value: &ObjectVersion) -> Result<()> {
    if value.bytes > 10_000_000_000 || !hash(&value.sha256) || !identifier(&value.version) {
        return Err(D::InvalidState.into());
    }
    Ok(())
}

pub(super) fn read_row(row: &[Cell]) -> Result<ObjectVersion> {
    let v = ObjectVersion {
        bytes: number(&row[0])?,
        sha256: text(&row[1])?,
        version: text(&row[2])?,
    };
    validate_version(&v)?;
    Ok(v)
}
