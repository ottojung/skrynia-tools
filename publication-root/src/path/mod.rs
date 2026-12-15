mod private;

/// Generic public-path grammar. App/version authority belongs to the caller,
/// never to this root program. Private roots are never publishable.
pub fn valid(path: &[u8]) -> bool {
    if path.is_empty()
        || path.len() > 4096
        || path[0] == b'/'
        || path.ends_with(b"/")
        || path.contains(&0)
        || path.contains(&b'\\')
    {
        return false;
    }
    let Ok(text) = core::str::from_utf8(path) else {
        return false;
    };
    if text.contains(['\n', '\r']) {
        return false;
    }
    let mut first = true;
    for part in text.split('/') {
        if part.is_empty() || part == "." || part == ".." {
            return false;
        }
        if first && private::is_private(part.as_bytes()) {
            return false;
        }
        first = false;
    }
    true
}
