use super::*;

struct Racing<'a>(&'a Fixture);
impl PushTransport for Racing<'_> {
    fn send(&self, _: &PushRequest) -> Result<Reply, IoFailure> {
        self.0.write("board/new");
        Ok(Reply {
            status: 201,
            retry_after_ms: None,
        })
    }
}

#[test]
fn new_generation_during_network_delivery_survives_old_ack() {
    let f = Fixture::new();
    f.write("board/one");
    let old = f
        .metadata
        .due(1000, 100)
        .unwrap()
        .pop()
        .unwrap()
        .pending
        .generation;
    assert_eq!(f.run(&Racing(&f), 1000).stale, 1);
    let pending = f.metadata.due(1000, 100).unwrap().pop().unwrap();
    assert!(pending.pending.generation > old);
    assert_eq!(f.run(&FakeTransport::new(201), 1000).acked, 1);
    assert!(f.metadata.due(1000, 100).unwrap().is_empty());
}
