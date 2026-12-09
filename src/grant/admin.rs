//! Grant administration request headers; issuer tokens only.
//! Delegation takes a parent user token; issuance and revocation take issuer tokens.
use super::{IssuerToken, Operation, UserToken, valid};
use anyhow::Result;
use serde_json::{Value, json};

const SAFE_MAX: u64 = 9_007_199_254_740_991;

pub fn delegate(
    t: &UserToken,
    l: &str,
    o: &[Operation],
    b: u64,
    n: u64,
) -> Result<(Value, Vec<u8>)> {
    valid::scope(l)?;
    if [b, n].iter().any(|v| !(1..=SAFE_MAX).contains(v)) {
        anyhow::bail!("invalid grant limits");
    }
    // Empty operations are valid: a grant may be narrowed to no operations.
    let names: Vec<&str> = o.iter().map(|op| op.as_str()).collect();
    let header = json!({"v": 1, "op": "delegate", "token": t.expose(), "locations": l, "operations": names, "maxBytes": b, "maxObjects": n});
    Ok((header, Vec::new()))
}

pub fn issue_token(issuer: &IssuerToken, id: &str) -> Result<(Value, Vec<u8>)> {
    valid::grant_id(id)?;
    Ok((
        json!({"v": 1, "op": "issueToken", "token": issuer.expose(), "id": id}),
        Vec::new(),
    ))
}

pub fn revoke_token(issuer: &IssuerToken, id: &str, user: &str) -> Result<(Value, Vec<u8>)> {
    valid::grant_id(id)?;
    valid::grant_id(user)?;
    let header =
        json!({"v": 1, "op": "revokeToken", "token": issuer.expose(), "id": id, "userId": user});
    Ok((header, Vec::new()))
}

pub fn revoke_grant(issuer: &IssuerToken, id: &str) -> Result<(Value, Vec<u8>)> {
    valid::grant_id(id)?;
    Ok((
        json!({"v": 1, "op": "revokeGrant", "token": issuer.expose(), "id": id}),
        Vec::new(),
    ))
}

#[cfg(test)]
mod tests {
    #[test]
    fn delegation_rules() {
        let t = super::UserToken::new("t").unwrap();
        let d = |b, n| super::delegate(&t, "a/*", &[], b, n).is_ok();
        assert!(d(1, 1) && !d(u64::MAX, 1) && crate::grant::valid::scope("a/b/").is_err());
    }
}
