pub fn valid_key(key: &str) -> bool {
    key.len() <= 255 && key_syntax(key)
}
fn key_syntax(key: &str) -> bool {
    !key.is_empty()
        && key.split('/').all(|part| {
            !part.is_empty()
                && part.bytes().enumerate().all(|(i, c)| {
                    c.is_ascii_alphanumeric() || c == b'_' || c == b'-' || (i > 0 && c == b'.')
                })
        })
}
pub fn valid_scope(loc: &str) -> bool {
    loc.len() <= 257
        && (loc == "*" || loc.is_empty() || {
            if let Some(prefix) = loc.strip_suffix('*') {
                key_syntax(prefix.strip_suffix('/').unwrap_or(prefix))
            } else {
                key_syntax(loc)
            }
        })
}
pub fn matches(loc: &str, key: &str) -> bool {
    if loc.is_empty() {
        false
    } else if let Some(prefix) = loc.strip_suffix('*') {
        key.starts_with(prefix)
    } else {
        key == loc
    }
}
pub fn subset(child: &str, parent: &str) -> bool {
    if !valid_scope(child) || !valid_scope(parent) {
        return false;
    }
    if child.is_empty() || parent == "*" {
        return true;
    }
    if let Some(prefix) = parent.strip_suffix('*') {
        child.starts_with(prefix)
    } else {
        child == parent
    }
}
pub(crate) fn identifier(s: &str) -> bool {
    s.len() == 32 && lower_hex(s)
}
pub(crate) fn hash(s: &str) -> bool {
    s.len() == 64 && lower_hex(s)
}
fn lower_hex(s: &str) -> bool {
    s.bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
