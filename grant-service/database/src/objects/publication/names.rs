use super::*;

/// A public file cannot also be a directory of public files.
pub(super) fn require_free_name(p: &mut Plan, key: &str) {
    for parent in parents(key) {
        p.require(
            "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM publications WHERE key=?1)",
            vec![cell(parent)],
            REFUSED,
        );
    }
    p.require(
        "SELECT 1 WHERE NOT EXISTS(SELECT 1 FROM publications WHERE key>=?1||'/' AND key<?1||'0')",
        vec![cell(key)],
        REFUSED,
    );
}
