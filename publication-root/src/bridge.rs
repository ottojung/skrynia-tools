use super::{frame::Request, host::Host, path};
pub const OK: i32 = 0;
pub const INVALID: i32 = -1;
pub const UNKNOWN: i32 = -3;

/// Authenticate outside this bridge. Validate the path before allocating
/// shared scratch space and never replay an uncertain provider outcome.
pub fn run<H: Host>(host: &mut H, request: &Request) -> i32 {
    if !path::valid(&request.path) {
        return INVALID;
    }
    host.invoke(request.publish, &request.path)
        .unwrap_or(UNKNOWN)
}
