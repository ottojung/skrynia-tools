use super::*;
use skrynia_grant_replication::links;

/// Names the provider never accepts are settled at once.
#[test]
fn withdrawing_an_impossible_name_leaves_nothing_pending() {
    let a = Host::leader("a");
    a.unpublish("publication-requests/1");
    assert!(a.texts("SELECT key FROM publication_pending").is_empty());
}

/// Links that cannot be made now do not keep others waiting.
#[test]
fn a_failing_link_does_not_block_the_others() {
    let a = Host::leader("a");
    let conn = a.conn();
    for i in 0..5 {
        // A row from another host, whose file is not here.
        let key = format!("a/{i}");
        conn.execute(
            "INSERT INTO publications VALUES(?1,1,?2,?3)",
            (&key, digest(b"x"), format!("{i:032x}")),
        )
        .unwrap();
        conn.execute(
            "INSERT INTO publication_pending(key,revert) VALUES(?1,0)",
            [key],
        )
        .unwrap();
    }
    a.write("b/1", b"one");
    let hash = digest(b"one");
    a.metadata.begin_publish(&a.token, "b/1", &hash).unwrap();
    let mut round = links::Round::new(true);
    for _ in 0..5 {
        let public = a.path("public");
        links::settle(&a.metadata, &a.links, &public, 2, &mut round).unwrap();
    }
    assert_eq!(fs::read(a.path("public/b/1")).unwrap(), b"one");
}
