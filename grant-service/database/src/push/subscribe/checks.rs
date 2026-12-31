use super::*;

fn exists() -> String {
    format!("EXISTS(SELECT 1 FROM subscriptions s WHERE {MATCHING})")
}

/// A matching subscription is refreshed with its capability. A new one needs
/// a user token with authority and quota. Order decides which error wins.
pub(super) fn require(p: &mut Plan, params: &[Cell]) {
    let user =
        "FROM credentials c JOIN grants g ON g.id=c.grant_id WHERE c.kind='user' AND c.hash=?5";
    let checks: [(usize, String, Error); 9] = [
        (4, "WHERE NOT @ OR ?4 IS NOT NULL".into(), Error::Push("capability_required")),
        (4, format!("WHERE NOT @ OR EXISTS(SELECT 1 FROM subscriptions s WHERE {MATCHING} AND s.cap_hash=?4)"), Error::Push("invalid_capability")),
        (3, "FROM push_config WHERE singleton=1 AND (@ OR (SELECT count(*) FROM subscriptions)<max_subscriptions)".into(), Error::Push("subscriptions_full")),
        (5, "WHERE @ OR ?5 IS NOT NULL".into(), Error::Push("grant_user_token_required")),
        (5, "WHERE @ OR EXISTS(SELECT 1 FROM credentials WHERE kind='user' AND hash=?5)".into(), D::InvalidUserToken.into()),
        (5, format!("WHERE @ OR EXISTS(SELECT 1 {user} AND g.operations&32<>0)"), D::ForbiddenOperation.into()),
        (5, format!("WHERE @ OR EXISTS(SELECT 1 {user} AND {SCOPE_SUBSET})"), D::OutsideScope.into()),
        (5, "WHERE @ OR NOT EXISTS(SELECT 1 FROM credentials c JOIN grant_ancestors a ON a.descendant=c.grant_id JOIN grants g ON g.id=a.ancestor JOIN grant_usage u ON u.id=g.id WHERE c.kind='user' AND c.hash=?5 AND (u.bytes+4096>g.max_bytes OR u.objects+1>g.max_objects))".into(), D::QuotaExceeded.into()),
        (6, "WHERE @ OR NOT EXISTS(SELECT 1 FROM subscriptions WHERE id=?6)".into(), D::RandomFailed.into()),
    ];
    for (n, sql, error) in checks {
        let sql = format!("SELECT 1 {}", sql.replace('@', &exists()));
        p.require(&sql, params[..n].to_vec(), error);
    }
}

pub(super) fn store(p: &mut Plan, params: &[Cell]) {
    p.add(
        &format!("UPDATE subscriptions AS s SET cap_hash=?7,p256dh=?8,auth=?9 WHERE {MATCHING}"),
        params.to_vec(),
    );
    p.add(&format!("INSERT INTO subscriptions SELECT ?6,c.grant_id,?2,?3,?1,?8,?9,?7 FROM credentials c WHERE c.kind='user' AND c.hash=?5 AND NOT {}", exists()), params.to_vec());
}
