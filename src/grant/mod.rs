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
pub use admin::{delegate, issue_token, revoke_grant, revoke_token};
pub use auth::{IssuerToken, UserToken};
pub use client::{RealTransport, Transport};
pub use error::{Failure, GrantError, send};
pub use parse::{Invocation, flag, parse, target};
pub use read::{get, head, inspect, list};
pub use write::{create, delete, modify};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Operation {
    Create,
    Modify,
    Delete,
    List,
    Delegate,
    Subscribe,
}

impl Operation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Modify => "modify",
            Self::Delete => "delete",
            Self::List => "list",
            Self::Delegate => "delegate",
            Self::Subscribe => "subscribe",
        }
    }
    pub fn parse(text: &str) -> Result<Self, anyhow::Error> {
        match text {
            "create" => Ok(Self::Create),
            "modify" => Ok(Self::Modify),
            "delete" => Ok(Self::Delete),
            "list" => Ok(Self::List),
            "delegate" => Ok(Self::Delegate),
            "subscribe" => Ok(Self::Subscribe),
            _ => Err(anyhow::anyhow!("unknown operation")),
        }
    }
}
