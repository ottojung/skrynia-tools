//! Loopback-only TLS push endpoint. Trust is injected only through
//! `HttpsTransport::for_test`, never through production configuration.
mod accept;
mod cases;
mod certs;
mod handshake;
mod http;
pub mod probe;
mod server;

pub use server::FakePushService;
pub const HOST: &str = "push.example.test";
pub const OTHER_HOST: &str = "other.example.test";

#[derive(Debug, Clone, Default)]
pub struct Seen {
    pub method: String,
    pub target: String,
    pub host: String,
    pub sni: Option<String>,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

pub struct ReplyPlan {
    pub status: u16,
    pub location: Option<String>,
}

impl ReplyPlan {
    pub fn status(status: u16) -> Self {
        Self {
            status,
            location: None,
        }
    }

    pub fn redirect(location: &str) -> Self {
        Self {
            status: 302,
            location: Some(location.into()),
        }
    }
}

pub fn proof() {
    cases::run();
}
