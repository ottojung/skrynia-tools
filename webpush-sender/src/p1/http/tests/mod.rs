//! Real HTTP test: P1 opcodes 20..=23 over the pinned loopback edge.
use super::cases::{PROGRAM_ID, SENTINEL, cfg, edge, res};
use super::{Client, HttpP1, MockEdge, Reply, Seen};
mod no_token;
use no_token::has_root_token_marker;

#[test]
fn opcodes_20_through_23_over_real_http() {
    let mock = MockEdge::start(Reply::Ok(res(0, b"ok")), PROGRAM_ID, 4);
    let io = HttpP1::new(edge(mock.port, PROGRAM_ID)).unwrap();
    let config = cfg();
    let client = super::Client::new(&config, &io).unwrap();
    client.hint_list().unwrap();
    client.hint_read(7).unwrap();
    client.hint_ack(7).unwrap();
    client.sub_fetch().unwrap();
    let seen = mock.seen();
    assert_eq!(seen.len(), 4);
    let ops: Vec<u8> = seen.iter().map(|s| s.body[33]).collect();
    assert_eq!(ops, vec![20, 21, 22, 23]);
    assert!(
        seen.iter()
            .all(|s| s.body.starts_with(&PROGRAM_ID) && s.body[32] == 1)
    );
    for request in &seen {
        assert_eq!(request.request_line, "POST / HTTP/1.1");
        assert!(!has_root_token_marker(request));
    }
}
