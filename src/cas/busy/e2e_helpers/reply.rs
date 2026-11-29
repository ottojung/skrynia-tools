use std::io::Write;
use std::net::TcpStream;

/// Each scripted response is bound to one per-request connection.
pub(super) fn reply(s: &mut TcpStream, r: &[u8]) -> anyhow::Result<()> {
    write!(
        s,
        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        r.len()
    )?;
    s.write_all(r)?;
    s.flush()?;
    Ok(())
}
