use super::accept::accept;
use super::observe::extra_connection;
use super::read::read_req;
use super::reply::reply;
use std::net::TcpListener;
use std::time::{Duration, Instant};

pub(crate) fn srv(
    rs: Vec<Vec<u8>>,
    expected: &[Vec<u8>],
) -> (String, std::thread::JoinHandle<anyhow::Result<()>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let u = format!("http://{}/", l.local_addr().unwrap());
    l.set_nonblocking(true).unwrap();
    let expected = expected.to_vec();
    let n = rs.len();
    let h = std::thread::spawn(move || -> anyhow::Result<()> {
        let until = Instant::now() + Duration::from_secs(5);
        let mut problem = None;
        for (i, r) in rs.into_iter().enumerate() {
            let mut s = accept(&l, until, i, n)?;
            s.set_read_timeout(Some(Duration::from_secs(2)))?;
            match read_req(&mut s, i) {
                Ok(body) => match expected.get(i) {
                    Some(want) if body != *want => {
                        problem = Some(anyhow::anyhow!("wire request {i} content mismatch"));
                    }
                    None => problem = Some(anyhow::anyhow!("no expected request {i}")),
                    _ => {}
                },
                Err(e) => problem = Some(e),
            }
            reply(&mut s, &r)?;
        }
        if extra_connection(&l)? {
            problem = Some(anyhow::anyhow!(
                "unexpected extra connection after {n} responses"
            ));
        }
        match problem {
            Some(e) => Err(e),
            None => Ok(()),
        }
    });
    (u, h)
}
