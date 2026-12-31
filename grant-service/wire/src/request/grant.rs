use serde::Deserialize;
use skrynia_grant_model::Operation;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Delegation {
    pub token: String,
    pub locations: String,
    pub operations: Vec<Operation>,
    pub max_bytes: u64,
    pub max_objects: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantAccess {
    pub token: String,
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TokenRevocation {
    pub token: String,
    pub id: String,
    pub user_id: String,
}
