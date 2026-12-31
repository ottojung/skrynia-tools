use super::*;
use skrynia_grant_replication::{RELEASE, apply, batch, client::Peers, server::*};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::{thread::sleep, time::Duration};

/// Answer like a leader that builds a large batch: spaces, then the batch.
fn answer(mut s: TcpStream, body: &[u8]) -> std::io::Result<()> {
    let _ = s.read(&mut [0; 65536])?;
    s.write_all(b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n")?;
    for _ in 0..12 {
        s.write_all(b"1\r\n \r\n")?;
        sleep(Duration::from_millis(250));
    }
    write!(s, "{:x}\r\n", body.len())?;
    s.write_all(body)?;
    s.write_all(b"\r\n0\r\n\r\n")
}

/// The time limit is for silence, not for the whole batch.
#[test]
fn a_batch_may_take_longer_than_the_time_limit() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    let (h, terms) = (a.state(), store::terms(&a.conn()).unwrap());
    let req = apply::request(&b.conn(), "b", h.term, &terms).unwrap();
    let mut body = vec![];
    batch::build(&mut a.conn(), &req, &mut body).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("a=http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || answer(listener.accept().unwrap().0, &body));
    let shared = served::shared(&b, "b", &url, "127.0.0.1:0".parse().unwrap());
    let leader = Status {
        release: RELEASE.into(),
        name: "a".into(),
        role: Role::Leader,
        serving: true,
        term: h.term,
        sequence: h.sequence,
        terms,
        handover: None,
    };
    let peers = Peers::patient(Duration::from_secs(1)).unwrap();
    let copied = peers.copy(&shared, &shared.config.peers[0], &leader);
    assert!(copied.unwrap().is_some());
}
