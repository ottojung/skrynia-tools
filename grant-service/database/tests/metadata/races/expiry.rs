use super::*;

#[test]
fn expiry_and_commit_have_one_serialized_outcome() {
    let f = Fixture::new();
    let m = &f.metadata;
    let v = version(m, b"x");
    let results = together(2, |i| {
        let m = Metadata::new(f.db.clone());
        match i {
            0 => m.create(&f.user.user_token, "board/a", &v),
            _ => m.expire_versions(UPLOAD_LEASE_MS, 1),
        }
    });
    assert_eq!(results[1], Ok(()));
    match &results[0] {
        Ok(()) => {
            assert_eq!(m.head("board/a").unwrap(), v);
            assert!(m.retired_versions(10).unwrap().is_empty());
        }
        Err(skrynia_grant_database::Error::Busy) => {
            assert_eq!(m.head("board/a"), denied(Denial::ObjectMissing));
            assert_eq!(m.retired_versions(10).unwrap(), vec![v.version]);
        }
        other => panic!("{other:?}"),
    }
}
