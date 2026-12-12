//! Classification of definitive grant denials.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GrantError {
    Unauthorized,
    Forbidden,
    NotFound,
    Exists,
    Quota,
    Request,
    Internal,
}

impl GrantError {
    pub fn from_server(name: &str) -> Self {
        match name {
            "invalid_grant_user_token" | "invalid_grant_issuer_token" => Self::Unauthorized,
            "grant_operation_forbidden" | "location_not_authorized" => Self::Forbidden,
            "object_not_found" | "grant_not_found" | "user_not_found" => Self::NotFound,
            "object_exists" | "path_conflict" | "content_mismatch" => Self::Exists,
            "grant_quota_exceeded" => Self::Quota,
            _ if name.starts_with("invalid_") => Self::Request,
            _ => Self::Internal,
        }
    }
}
