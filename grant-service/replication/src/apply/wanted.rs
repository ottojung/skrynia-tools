use super::*;

pub struct Wanted {
    pub version: String,
    pub bytes: u64,
    pub sha256: String,
}

pub(super) fn wanted(t: &str, row: &[Value]) -> Result<Option<Wanted>> {
    if !matches!(t, "objects" | "publications") {
        return Ok(None);
    }
    // Both tables are (key, bytes, sha256, version).
    let [_, bytes, sha256, version] = row else {
        return Err("invalid object row".into());
    };
    let w = Wanted {
        version: version.as_str().ok_or("invalid version")?.into(),
        bytes: bytes.as_u64().ok_or("invalid length")?,
        sha256: sha256.as_str().ok_or("invalid digest")?.into(),
    };
    if !identifier(&w.version) {
        return Err("invalid version".into());
    }
    Ok(Some(w))
}
