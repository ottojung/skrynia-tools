use std::io::Read;
use std::net::TcpStream;

/// Consume exactly one scripted HTTP request and return its native frame.
pub(super) fn read_req(s: &mut TcpStream, i: usize) -> anyhow::Result<Vec<u8>> {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 4096];
    let head_end = loop {
        let nread = s.read(&mut tmp)?;
        anyhow::ensure!(nread != 0, "unexpected eof reading request {i}");
        buf.extend_from_slice(&tmp[..nread]);
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
        anyhow::ensure!(buf.len() <= 65536, "request header too large");
    };
    let head = std::str::from_utf8(&buf[..head_end])?;
    let first = head.lines().next().unwrap_or("");
    anyhow::ensure!(
        first == "POST / HTTP/1.1",
        "unexpected request line {first:?}"
    );
    let clen = head
        .lines()
        .find_map(|l| {
            let (k, v) = l.split_once(':')?;
            k.eq_ignore_ascii_case("content-length")
                .then(|| v.trim().parse::<usize>().ok())
                .flatten()
        })
        .ok_or_else(|| anyhow::anyhow!("missing content-length at {i}"))?;
    while buf.len() < head_end + clen {
        let nread = s.read(&mut tmp)?;
        anyhow::ensure!(nread != 0, "unexpected eof reading body {i}");
        buf.extend_from_slice(&tmp[..nread]);
    }
    Ok(buf[head_end..head_end + clen].to_vec())
}
