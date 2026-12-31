use super::{Error, Plan};
use crate::error_frame;

pub(super) fn error_name(e: Error) -> &'static str {
    match e {
        Error::InvalidKey => "invalid_key",
        Error::InvalidLocations => "invalid_locations",
        Error::InvalidOperations => "invalid_operations",
        Error::InvalidLimits => "invalid_grant_limits",
        Error::InvalidPrecondition => "invalid_precondition",
        Error::InvalidUserToken => "invalid_grant_user_token",
        Error::InvalidIssuerToken => "invalid_grant_issuer_token",
        Error::ForbiddenOperation => "grant_operation_forbidden",
        Error::OutsideScope => "location_not_authorized",
        Error::GrantMissing => "grant_not_found",
        Error::CredentialMissing => "user_not_found",
        Error::ObjectMissing => "object_not_found",
        Error::ObjectExists => "object_exists",
        Error::PathConflict => "path_conflict",
        Error::ContentMismatch => "content_mismatch",
        Error::QuotaExceeded => "grant_quota_exceeded",
        Error::InvalidPage => "invalid_page",
        Error::InvalidState | Error::RandomFailed => "internal",
    }
}

pub fn error_frame_for(e: Error) -> Vec<u8> {
    error_frame(error_name(e))
}

pub(super) fn fail(name: &str) -> Plan {
    Plan {
        reply: error_frame(name),
        mutation: None,
    }
}
