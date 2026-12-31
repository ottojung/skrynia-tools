use super::*;

pub(crate) fn require_user(p: &mut Plan, token: &str, op: Operation) {
    p.require(
        &format!("SELECT 1 {USER}"),
        vec![cell(token)],
        D::InvalidUserToken,
    );
    p.require(
        &format!("SELECT 1 {USER} AND g.operations&?2<>0"),
        vec![cell(token), Cell::Integer(bit(op))],
        D::ForbiddenOperation,
    );
}

pub(crate) fn require_key(p: &mut Plan, token: &str, key: &str, op: Operation) {
    require_user(p, token, op);
    p.require(
        &format!("SELECT 1 {USER} AND {SCOPE_KEY}"),
        vec![cell(token), cell(key)],
        D::OutsideScope,
    );
}

pub(crate) fn require_scope(p: &mut Plan, token: &str, scope: &str) {
    p.require(
        &format!("SELECT 1 {USER} AND {SCOPE_SUBSET}"),
        vec![cell(token), cell(scope)],
        D::OutsideScope,
    );
}

pub(crate) fn require_issuer(p: &mut Plan, id: &str, token: &str) {
    p.require(
        "SELECT 1 FROM grants WHERE id=?1",
        vec![cell(id)],
        D::GrantMissing,
    );
    p.require(
        "SELECT 1 FROM credentials WHERE grant_id=?1 AND kind='issuer' AND hash=?2",
        vec![cell(id), cell(token)],
        D::InvalidIssuerToken,
    );
}
