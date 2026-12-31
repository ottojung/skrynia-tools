use crate::{
    Keys, PushState, Subscription, normalize_events, parse_endpoint, same_events, valid_keys,
};
use skrynia_grant_model::{Error, Random, State, digest};

mod change;
mod subscribe;
mod types;
pub use types::{PushConfig, PushError, Registration, SubscribeResult};

fn random_hex<const N: usize>(r: &mut impl Random) -> Result<String, PushError> {
    let mut bytes = [0; N];
    r.fill(&mut bytes).map_err(|_| PushError::Internal)?;
    Ok(hex::encode(bytes))
}

fn require_capability(sub: &Subscription, cap: &str) -> Result<(), PushError> {
    if digest(cap.as_bytes()) != sub.cap_hash {
        return Err(PushError::Named("invalid_capability"));
    }
    Ok(())
}

fn map_grant(e: Error) -> PushError {
    PushError::Named(match e {
        Error::InvalidUserToken => "invalid_grant_user_token",
        Error::ForbiddenOperation => "grant_operation_forbidden",
        Error::OutsideScope => "location_not_authorized",
        Error::QuotaExceeded => "grant_quota_exceeded",
        _ => "internal",
    })
}
