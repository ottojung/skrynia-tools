use super::*;
use reqwest::blocking::{Client, RequestBuilder};
use skrynia_grant_database::{Metadata, reclaim::Reclaimer};
use skrynia_grant_replication::{apply, server::*};
use skrynia_sqlite_provider::Database;

mod heard;
mod news;
mod server;
use server::serve;
pub use server::shared;

const SECRET: &str = "a secret for this test and no other";

fn send(r: RequestBuilder) -> reqwest::blocking::Response {
    r.bearer_auth(SECRET).header(NAME, "b").send().unwrap()
}

fn seen(term: i64, sequence: i64, wait: bool) -> Seen {
    Seen {
        name: "b".into(),
        role: Role::Replica,
        serving: false,
        term,
        sequence,
        terms: String::new(),
        wait,
    }
}

const FULL: &str = "CREATE TRIGGER full BEFORE INSERT ON replication_peers
    BEGIN SELECT RAISE(ABORT,'disk full'); END;";

/// From the batch until the replica reports its position, the leader keeps
/// the files that the batch names.
#[test]
fn replaced_files_stay_while_a_replica_fetches() {
    let a = Host::leader("a");
    a.write("x/1", b"one");
    let old = a.metadata.head("x/1").unwrap().version;
    let b = Host::replica("b", &a);
    let ((shared, url), http) = (serve(&a), Client::new());
    let (term, end) = (a.state().term, a.state().sequence);
    let req = apply::request(&b.conn(), "b", term, &store::terms(&a.conn()).unwrap());
    let batch = send(http.post(format!("{url}/batch")).json(&req.unwrap()));
    assert!(batch.text().unwrap().contains(&old));
    a.write("x/1", b"two");
    let collect = || {
        let metadata = Metadata::new(Database::initialize(&a.path("grant.db")).unwrap());
        let r = Reclaimer::new(metadata, a.path("versions")).unwrap();
        r.retire(0, 100, shared.holds.oldest()).unwrap()
    };
    assert_eq!(collect(), 0);
    let file = send(http.get(format!("{url}/files/{old}")));
    assert_eq!(file.bytes().unwrap(), b"one"[..]);
    let seen = seen(term, end, false);
    // A full disk keeps the leader from recording it, but not from answering.
    a.conn().execute_batch(FULL).unwrap();
    let status = send(http.get(format!("{url}/status")).query(&seen));
    assert!(status.status().is_success());
    assert_eq!(collect(), 1);
    assert_eq!(send(http.get(format!("{url}/files/{old}"))).status(), 404);
    let stranger = http.get(format!("{url}/files/{old}")).send().unwrap();
    assert_eq!(stranger.status(), 401);
}
