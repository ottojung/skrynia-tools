use super::{IssuerToken, valid};
use anyhow::Result;
use serde_json::{Value, json};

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
    let h =
        json!({"v": 1, "op": "revokeToken", "token": issuer.expose(), "id": id, "userId": user});
    Ok((h, Vec::new()))
}

pub fn revoke_grant(issuer: &IssuerToken, id: &str) -> Result<(Value, Vec<u8>)> {
    valid::grant_id(id)?;
    Ok((
        json!({"v": 1, "op": "revokeGrant", "token": issuer.expose(), "id": id}),
        Vec::new(),
    ))
}
