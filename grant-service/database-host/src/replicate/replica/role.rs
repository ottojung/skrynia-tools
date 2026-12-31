use super::*;

/// A takeover must not wait for a slow or dead connection. An unfinished
/// copy is abandoned; it has installed nothing.
pub(super) fn watch(path: std::path::PathBuf, poll: Duration) {
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(poll);
            let host = store::open(&path).and_then(|c| store::host(&c));
            if host.is_ok_and(|h| h.role == Role::Leader) {
                restart();
            }
        }
    });
}
