//! Opaque POST transport for the shared grant request frame.
//! The 32-byte program ID only routes; the grant credential authorizes.
use super::error::{Failure, GrantError};
use super::frame;
mod http;
mod stream;
pub use http::RealTransport;
pub use stream::{BodySource, send_stream};
pub trait Transport {
    fn post(&self, endpoint: &str, program: &str, payload: &[u8]) -> Result<Vec<u8>, String>;
}

#[cfg(test)]
mod tests {
    #[test]
    fn malformed_replies_are_rejected() {
        assert!(crate::grant::frame::decode_response(b"\0\0\0\0").is_err());
    }
}
