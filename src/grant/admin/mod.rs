//! Grant administration request headers; issuer tokens only.
//! Delegation takes a parent user token; issuance and revocation take issuer tokens.
use super::{IssuerToken, UserToken, valid};
mod delegate;
mod manage;
mod push;
mod revoke;
pub use delegate::delegate;
pub use manage::{unsubscribe, update_subscription};
pub use push::{subscribe, vapid};
pub use revoke::{issue_token, revoke_grant, revoke_token};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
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
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Create => "create",
            Self::Modify => "modify",
            Self::Delete => "delete",
            Self::List => "list",
            Self::Delegate => "delegate",
            Self::Subscribe => "subscribe",
            Self::Publish => "publish",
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
            "publish" => Ok(Self::Publish),
            _ => Err(anyhow::anyhow!("unknown operation")),
        }
    }
}
