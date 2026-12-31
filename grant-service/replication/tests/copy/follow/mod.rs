use super::*;

mod details;
mod served;
mod slow;

#[test]
fn replicas_follow_random_changes() {
    let a = Host::leader("a");
    let b = Host::replica("b", &a);
    let mut e = Entropy(1);
    mutate(&a, &mut e, 40);
    let (first, _) = copy(&a, &b);
    assert!(first.unwrap().full);
    same(&a, &b);
    for round in 0..15 {
        mutate(&a, &mut e, 1 + round % 9);
        if round % 4 == 0 {
            a.prune(&["b"]);
        }
        if let (Some(h), _) = copy(&a, &b) {
            assert!(!h.full);
        }
        same(&a, &b);
        assert!(copy(&a, &b).0.is_none());
    }
}

#[test]
fn tracked_columns_match_the_schema() {
    let a = Host::leader("a");
    for t in skrynia_grant_database::tracking::TABLES {
        let columns = a.texts(&format!(
            "SELECT name FROM pragma_table_info('{}') ORDER BY cid",
            t.name
        ));
        assert_eq!(columns, t.columns, "{}", t.name);
    }
}
