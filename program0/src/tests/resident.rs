use super::{entry, fake, repository};

fn invoke(id: &[u8; 32], expected: &[u8]) {
    let (i, o) = fake::request(id.to_vec());
    assert_eq!(entry::skrynia_main(i, o), 0);
    fake::inspect(|s| assert_eq!(s.eval_code, expected));
}

#[test]
fn hot_alternation_does_not_open_either_disk_program() {
    let a = [1; 32];
    let mut b = a;
    b[31] = 0;
    let path = |id| String::from_utf8(repository::path(id).to_vec()).unwrap();
    fake::seed(
        vec![],
        vec![(path(&a), b"one".to_vec()), (path(&b), b"two".to_vec())],
    );
    invoke(&a, b"one");
    invoke(&b, b"two");
    // The fixture removes both files so any disk fallback would fail.
    fake::S.with(|s| s.borrow_mut().files.clear());
    for _ in 0..4 {
        invoke(&a, b"one");
        invoke(&b, b"two");
    }
}
