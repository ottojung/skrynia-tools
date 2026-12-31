use super::*;

pub(super) fn parents(key: &str) -> impl Iterator<Item = &str> {
    key.match_indices('/').map(|(i, _)| &key[..i])
}

pub(super) fn require_create_target(p: &mut Plan, key: &str) {
    p.require(
        "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM objects WHERE key=?1)",
        vec![cell(key)],
        D::ObjectExists,
    );
    p.require(
        "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM directories WHERE key=?1)",
        vec![cell(key)],
        D::PathConflict,
    );
    for parent in parents(key) {
        p.require(
            "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM objects WHERE key=?1)",
            vec![cell(parent)],
            D::PathConflict,
        );
    }
}

pub(super) fn require_current(p: &mut Plan, key: &str, expected: Option<&str>) {
    if expected.is_some_and(|h| !hash(h)) {
        p.reject(D::InvalidPrecondition);
    }
    p.require(
        "SELECT 1 FROM objects WHERE key=?1",
        vec![cell(key)],
        D::ObjectMissing,
    );
    if let Some(expected) = expected {
        p.require(
            "SELECT 1 FROM objects WHERE key=?1 AND sha256=?2",
            vec![cell(key), cell(expected)],
            D::ContentMismatch,
        );
    }
}
