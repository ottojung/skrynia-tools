use super::SkryniaClient;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

pub(super) fn srv(rs: Vec<Vec<u8>>) -> (String, std::thread::JoinHandle<()>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let u = format!("http://{}/", l.local_addr().unwrap());
    l.set_nonblocking(true).unwrap();
    let h = std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(5);
        for r in rs {
            let mut s = loop {
                match l.accept() {
                    Ok((s, _)) => break s,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        if Instant::now() > until {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => return,
                }
            };
            s.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut b = vec![0u8; 2048];
            let _ = s.read(&mut b);
            let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\n\r\n", r.len());
            let _ = s.write_all(&r);
            let _ = s.flush();
        }
    });
    (u, h)
}
pub(super) fn fr(b: Vec<u8>, st: u8) -> Vec<u8> {
    let mut f = vec![1, st];
    f.extend_from_slice(&(b.len() as u32).to_le_bytes());
    f.extend(b);
    f
}
pub(super) fn applied(v: &[u8]) -> Vec<u8> {
    fr(Sha256::digest(v).to_vec(), 0)
}
pub(super) fn caps() -> (String, String) {
    let w = [7u8; 32];
    (hex::encode(Sha256::digest(w)), hex::encode(w))
}
pub(super) fn client(url: &str, rc: &str, wc: &str) -> anyhow::Result<SkryniaClient> {
    SkryniaClient::new(url, "edgecap123456789012345678901234", rc, Some(wc))
}
