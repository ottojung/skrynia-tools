use super::Operation;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Credential {
    pub id: String,
    pub hash: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Grant {
    pub id: String,
    pub parent: Option<String>,
    pub locations: String,
    pub operations: Vec<Operation>,
    pub max_bytes: Option<u64>,
    pub max_objects: Option<u64>,
    pub issuer_hash: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_issuer_token: Option<String>,
    #[serde(rename = "users")]
    pub credentials: Vec<Credential>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GrantSpec {
    pub locations: String,
    pub operations: Vec<Operation>,
    pub max_bytes: u64,
    pub max_objects: u64,
}
