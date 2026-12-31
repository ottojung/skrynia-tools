use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    Create,
    Modify,
    Delete,
    List,
    Delegate,
    Subscribe,
    Publish,
}
impl Operation {
    pub const ALL: [Self; 7] = [
        Self::Create,
        Self::Modify,
        Self::Delete,
        Self::List,
        Self::Delegate,
        Self::Subscribe,
        Self::Publish,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidKey,
    InvalidLocations,
    InvalidOperations,
    InvalidLimits,
    InvalidPrecondition,
    InvalidUserToken,
    InvalidIssuerToken,
    ForbiddenOperation,
    OutsideScope,
    GrantMissing,
    CredentialMissing,
    ObjectMissing,
    ObjectExists,
    PathConflict,
    ContentMismatch,
    QuotaExceeded,
    InvalidPage,
    InvalidState,
    RandomFailed,
}
pub type Result<T> = std::result::Result<T, Error>;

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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ObjectMeta {
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Page {
    pub keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next: Option<String>,
}

impl Grant {
    pub fn issued(&self, token: String) -> IssuedGrant {
        IssuedGrant {
            id: self.id.clone(),
            issuer_token: token,
            locations: self.locations.clone(),
            operations: self.operations.clone(),
            max_bytes: self.max_bytes,
            max_objects: self.max_objects,
        }
    }
    pub fn view(&self, usage: Usage) -> GrantView {
        GrantView {
            id: self.id.clone(),
            parent: self.parent.clone(),
            locations: self.locations.clone(),
            operations: self.operations.clone(),
            max_bytes: self.max_bytes,
            max_objects: self.max_objects,
            user_count: self.credentials.len(),
            usage,
        }
    }
}
