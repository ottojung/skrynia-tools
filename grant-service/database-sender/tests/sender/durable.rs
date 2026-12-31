use super::*;

#[test]
fn ack_is_durable_and_does_not_replay_after_reopen() {
    let f = Fixture::new();
    f.write("board/one");
    let t = FakeTransport::new(201);
    assert_eq!(f.run(&t, 1000).acked, 1);
    let requests = t.requests();
    assert_eq!(requests.len(), 1);
    assert!(!requests[0].body.is_empty());
    assert_eq!(requests[0].ttl, 3600);
    let reopened = Metadata::new(Database::initialize(&f._dir.path().join("grant.db")).unwrap());
    assert!(reopened.due(1000, 100).unwrap().is_empty());
    assert_eq!(f.run(&t, 1000).due, 0);
    assert_eq!(t.requests().len(), 1);
}

#[test]
fn retry_deadline_and_exhaustion_are_durable() {
    let f = Fixture::new();
    f.write("board/one");
    let t = FakeTransport::new(503);
    assert_eq!(f.run(&t, 1000).retried, 1);
    assert_eq!(f.run(&t, 1999).due, 0);
    assert_eq!(f.run(&t, 2000).retired, 1);
    f.write("board/two");
    assert_eq!(f.run(&t, 5000).due, 0);
    assert_eq!(t.requests().len(), 2);
}
