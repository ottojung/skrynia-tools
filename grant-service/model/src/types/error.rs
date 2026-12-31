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
