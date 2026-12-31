use super::*;
use skrynia_grant_replication::config::Limit;

const LIMIT: Limit = Limit {
    percent: 25,
    floor: 40,
};

impl Host {
    pub fn prune(&self, peers: &[&str]) -> Vec<String> {
        let peers: Vec<_> = peers.iter().map(|p| p.to_string()).collect();
        store::prune(&mut self.conn(), &peers, LIMIT).unwrap()
    }
}

#[test]
fn the_log_is_bounded_and_a_late_replica_gets_a_full_pass() {
    let a = Host::leader("a");
    let (b, c) = (Host::replica("b", &a), Host::replica("c", &a));
    for i in 0..60 {
        a.write(&format!("x/{i}"), b"first");
    }
    copy(&a, &b);
    copy(&a, &c);
    let allowed = |h: &Host| (h.state().rows as u64 * LIMIT.percent / 100).max(LIMIT.floor) as i64;
    for _ in 0..5 {
        a.write("x/1", b"again");
    }
    assert!(a.prune(&["b", "c"]).is_empty());
    copy(&a, &c);
    let mut dropped = vec![];
    for i in 0..60 {
        a.write(&format!("x/{i}"), b"second");
        dropped.extend(a.prune(&["b", "c"]));
        copy(&a, &c);
        assert!(a.state().changed <= allowed(&a));
    }
    assert_eq!(dropped, ["b"]);
    let (header, work) = copy(&a, &b);
    assert!(header.unwrap().full);
    assert_eq!(work.files, 60);
    same(&a, &b);
    assert!(!copy(&a, &c).0.is_some_and(|h| h.full));
}
