//! Grant credential roles: user tokens authorize calls, issuer tokens mint them.
//! The nominal types keep the two credentials distinct at every call site.
use anyhow::{Result, bail};

pub struct UserToken(String);
pub struct IssuerToken(String);

impl UserToken {
    pub fn new(token: &str) -> Result<Self> {
        if token.is_empty() {
            bail!("user token is required");
        }
        Ok(Self(token.into()))
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl IssuerToken {
    pub fn new(token: &str) -> Result<Self> {
        if token.is_empty() {
            bail!("issuer token is required");
        }
        Ok(Self(token.into()))
    }
    pub fn expose(&self) -> &str {
        &self.0
    }
}
