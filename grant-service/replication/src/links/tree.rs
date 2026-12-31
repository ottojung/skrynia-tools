use super::Path;

/// Removes directories only while they are empty; never follows symlinks.
pub(super) fn remove_empty(dir: &Path) {
    let Ok(meta) = std::fs::symlink_metadata(dir) else {
        return;
    };
    if !meta.is_dir() {
        return;
    }
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            remove_empty(&entry.path());
        }
    }
    let _ = std::fs::remove_dir(dir);
}
