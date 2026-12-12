//! Shared grant request client for the ordinary grant interface.
//! All apps, the CLI and the web admin use these exact operations.
//! Authority comes from the supplied grant credential, never the client.
mod admin;
mod auth;
mod client;
mod error;
mod frame;
mod parse;
mod read;
mod valid;
mod write;
use super::wire::ProgramId;
pub use admin::{
    Operation, delegate, issue_token, revoke_grant, revoke_token, subscribe, unsubscribe,
    update_subscription, vapid,
};
pub use auth::{IssuerToken, UserToken};
pub use client::{BodySource, RealTransport, Transport, send_stream};
pub use error::{Failure, GrantError, send};
pub use parse::{Invocation, flag, parse, target};
pub use read::{get, head, inspect, list};
pub use write::{create, delete, modify, publish, unpublish};
