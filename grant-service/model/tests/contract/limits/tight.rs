use super::*;

#[test]
fn one_byte_less_than_the_allowance_rejects_a_full_object() {
    const MAX: u64 = 1024 * 1024;
    const ALLOWANCE: u64 = MAX + 512 + 2048;
    let mut f = Fixture::new();
    let ops = [Operation::Create, Operation::Modify, Operation::Delete];
    let mut parent_ops = ops.to_vec();
    parent_ops.push(Operation::Delegate);
    let body = vec![0x61; MAX as usize];
    // One byte short of the allowance rejects a full-size create. The
    // tight child lives under a roomy parent so only its own quota binds.
    let key2 = format!("kawun/{}", "cd".repeat(32));
    let (_roomy, roomy_token) = f.child(
        &f.token.user_token.clone(),
        "kawun/*",
        &parent_ops,
        ALLOWANCE * 4,
        10,
    );
    let (_tight, tight_cred) = f.child(&roomy_token.user_token, &key2, &ops, ALLOWANCE - 1, 1);
    assert_eq!(
        f.state.create(&tight_cred.user_token, &key2, &body),
        Err(Error::QuotaExceeded)
    );
}
