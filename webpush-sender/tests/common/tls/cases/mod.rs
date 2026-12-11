//! Direct `HttpsTransport::for_test` + `PushRequest` loopback proofs.
mod happy;
mod pinned;
mod production;
mod status;
mod trust;

pub use super::probe;
pub use super::{FakePushService, HOST, OTHER_HOST, ReplyPlan, Seen};

pub fn run() {
    happy::happy();
    pinned::pinned();
    trust::wrong_trust();
    status::redirects_and_status();
    production::production();
}
