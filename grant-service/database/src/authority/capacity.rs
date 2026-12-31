use super::*;

pub(crate) fn capacity_user(p: &mut Plan, token: &str, bytes: i64, objects: i64) {
    p.require(
        "SELECT 1 WHERE NOT EXISTS(
        SELECT 1 FROM credentials c JOIN grant_ancestors a ON a.descendant=c.grant_id
        JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id
        WHERE c.kind='user' AND c.hash=?1
        AND (u.bytes+?2>g.max_bytes OR u.objects+?3>g.max_objects))",
        vec![cell(token), Cell::Integer(bytes), Cell::Integer(objects)],
        D::QuotaExceeded,
    );
}
