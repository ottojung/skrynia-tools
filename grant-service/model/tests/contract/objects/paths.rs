use super::*;

#[test]
fn hierarchical_paths_are_public_objects_and_directories_are_not() {
    let mut f = Fixture::new();
    let (g, t) = f.root_child("apps/theorem-lab/*", &Operation::ALL, 100_000, 10);
    let token = &t.user_token;
    f.state
        .create(token, "apps/theorem-lab/index.html", b"html")
        .unwrap();
    f.state
        .create(token, "apps/theorem-lab/assets/main.js", b"js")
        .unwrap();
    assert_eq!(
        f.state
            .list(token, "apps/theorem-lab/*", 10, None)
            .unwrap()
            .keys,
        vec![
            "apps/theorem-lab/assets/main.js",
            "apps/theorem-lab/index.html"
        ]
    );
    assert_eq!(
        f.state.inspect(&g.id, token).unwrap().usage,
        Usage {
            bytes: 2048 + 1024 + 6,
            objects: 2
        }
    );
    assert_eq!(
        f.state
            .create(token, "apps/theorem-lab/index.html/child", b"x"),
        Err(Error::PathConflict)
    );
    assert_eq!(
        f.state.create(token, "apps/theorem-lab/assets", b"x"),
        Err(Error::PathConflict)
    );
    f.state
        .delete(token, "apps/theorem-lab/assets/main.js", None)
        .unwrap();
    assert_eq!(
        f.state.create(token, "apps/theorem-lab/assets", b"x"),
        Err(Error::PathConflict)
    );
    f.state.validate().unwrap();
}
