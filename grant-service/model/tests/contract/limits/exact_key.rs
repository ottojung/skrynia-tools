use super::*;

#[test]
fn kawun_exact_key_child_quota_covers_full_object_plus_overhead() {
    // Mirrors the Kawun create path: a delegate-capable parent scoped to the
    // app namespace mints an exact-key child with a finite byte allowance,
    // one credential is issued, and a full 1 MiB object is created and
    // replaced through the child credential only. Usage is inclusive of the
    // grant itself: every object charges its bytes plus 512 overhead, and
    // every grant charges 2048 for itself and for each descendant grant.
    const MAX: u64 = 1024 * 1024;
    const ALLOWANCE: u64 = MAX + 512 + 2048;
    // The parent additionally carries its own 2048 descendant metadata.
    const PARENT_ALLOWANCE: u64 = MAX + 512 + 2048 + 2048;
    let mut f = Fixture::new();
    let key = format!("kawun/{}", "ab".repeat(32));
    let ops = [Operation::Create, Operation::Modify, Operation::Delete];
    let mut parent_ops = ops.to_vec();
    parent_ops.push(Operation::Delegate);
    let (parent, parent_token) = f.child(
        &f.token.user_token.clone(),
        "kawun/*",
        &parent_ops,
        PARENT_ALLOWANCE,
        10,
    );
    assert_eq!(parent.locations, "kawun/*");
    let (child, cred) = f.child(&parent_token.user_token, &key, &ops, ALLOWANCE, 1);
    assert_eq!(child.locations, key);
    assert_eq!(child.operations, ops);
    let body = vec![0x61; MAX as usize];
    let meta = f.state.create(&cred.user_token, &key, &body).unwrap();
    assert_eq!(meta.bytes, MAX);
    let again = vec![0x62; MAX as usize];
    f.state
        .modify(&cred.user_token, &key, Some(&meta.sha256), &again)
        .unwrap();
    let key2 = format!("kawun/{}", "cd".repeat(32));
    // The parent already carries this child's 2048 metadata, so a second
    // child no longer fits: the parent consumes all descendant metadata.
    assert_eq!(
        f.state.create_grant(
            &parent_token.user_token,
            GrantSpec {
                locations: key2.clone(),
                operations: ops.to_vec(),
                max_bytes: ALLOWANCE,
                max_objects: 1,
            },
            &mut f.random,
        ),
        Err(Error::QuotaExceeded)
    );
    f.state.validate().unwrap();
}
