use std::net::TcpListener;
use std::time::{Duration, Instant};

const OBSERVE: Duration = Duration::from_millis(200);

/// Bounded check that the client sent no request beyond the scripted replies.
pub(super) fn extra_connection(l: &TcpListener) -> anyhow::Result<bool> {
    let until = Instant::now() + OBSERVE;
    while Instant::now() < until {
        match l.accept() {
            Ok(_) => return Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(e) => return Err(e.into()),
        }
    }
    Ok(false)
}
