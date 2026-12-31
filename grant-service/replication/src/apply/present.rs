use super::*;

/// Is this file here already? One that no row names yet may be left from a
/// copy that was abandoned, so its content is checked again.
pub(super) fn present(path: &Path, w: &Wanted, named: bool) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() && named && m.len() == w.bytes => Ok(true),
        Ok(m) if m.is_file() && !named => {
            Ok(verified(File::open(path)?, w, &mut std::io::sink()).is_ok())
        }
        Ok(_) => Err("unexpected object file".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}
