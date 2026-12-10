//! Fail-closed precondition checks before any socket is opened.
use super::{PushRequest, is_global, parse_authority};

/// Address policy for the pinned IP. Production always requires a global
/// unicast pin; the feature-gated loopback fixture may pin a local address.
#[derive(Clone, Copy)]
pub enum IpPolicy {
    GlobalOnly,
    #[cfg(feature = "test-transport")]
    Fixture(u16),
}

impl IpPolicy {
    pub fn connect_port(self, requested: u16) -> u16 {
        match self {
            Self::GlobalOnly => requested,
            #[cfg(feature = "test-transport")]
            Self::Fixture(port) => port,
        }
    }
}

pub fn valid(req: &PushRequest, policy: IpPolicy) -> bool {
    let Ok(auth) = parse_authority(&req.host) else {
        return false;
    };
    let ok = auth.host == req.host
        && req.port != 0
        && req.path.starts_with('/')
        && !req
            .path
            .bytes()
            .any(|b| b < 0x20 || b == 0x7f || b == b'#' || b == b'\\');
    ok && match policy {
        IpPolicy::GlobalOnly => is_global(req.ip),
        #[cfg(feature = "test-transport")]
        IpPolicy::Fixture(_) => true,
    }
}

#[cfg(test)]
mod authority;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod support;
