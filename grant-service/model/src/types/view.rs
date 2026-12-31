use super::Operation;
use serde::Serialize;

mod build;
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssuedGrant {
    pub id: String,
    pub issuer_token: String,
    pub locations: String,
    pub operations: Vec<Operation>,
    pub max_bytes: Option<u64>,
    pub max_objects: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssuedCredential {
    pub grant_id: String,
    pub user_id: String,
    pub user_token: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Usage {
    pub bytes: u64,
    pub objects: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GrantView {
    pub id: String,
    pub parent: Option<String>,
    pub locations: String,
    pub operations: Vec<Operation>,
    pub max_bytes: Option<u64>,
    pub max_objects: Option<u64>,
    pub user_count: usize,
    pub usage: Usage,
}
