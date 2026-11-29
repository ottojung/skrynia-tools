use std::io;
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

const WAIT: Duration = Duration::from_millis(5);

pub(super) fn accept(
    l: &TcpListener,
    until: Instant,
    i: usize,
    n: usize,
) -> anyhow::Result<TcpStream> {
    loop {
        match l.accept() {
            Ok((s, _)) => return Ok(s),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                if Instant::now() > until {
                    anyhow::bail!("mock accept timeout at request {i}/{n}");
                }
                std::thread::sleep(WAIT);
            }
            Err(e) => return Err(e.into()),
        }
    }
}
