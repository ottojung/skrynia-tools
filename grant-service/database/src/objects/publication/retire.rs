use super::*;

/// Retire a version that nothing names any more.
pub(super) fn retire(p: &mut Plan, version: &str) {
    p.add(
        "INSERT INTO retired_versions(version,sequence) SELECT v.version,(SELECT sequence FROM replication_state) FROM (SELECT ?1 AS version) v
            WHERE NOT EXISTS(SELECT 1 FROM objects WHERE version=v.version)
            AND NOT EXISTS(SELECT 1 FROM publications WHERE version=v.version)
            AND NOT EXISTS(SELECT 1 FROM publication_pending WHERE prior_version=v.version)
            ON CONFLICT(version) DO NOTHING",
        vec![cell(version)],
    );
}

/// An unsettled earlier publish of this key loses its version here.
pub(super) fn retire_unsettled(p: &mut Plan, key: &str) {
    p.add(
        "INSERT INTO retired_versions(version,sequence) SELECT b.version,(SELECT sequence FROM replication_state) FROM publications b
        WHERE b.key=?1 AND NOT EXISTS(SELECT 1 FROM objects WHERE version=b.version)
        AND NOT EXISTS(SELECT 1 FROM publications WHERE version=b.version AND key<>?1)
        AND NOT EXISTS(SELECT 1 FROM publication_pending WHERE prior_version=b.version)
        ON CONFLICT(version) DO NOTHING",
        vec![cell(key)],
    );
}
