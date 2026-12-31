use super::*;

pub fn unauthorized_is_rejected_before_staging(s: &Stack) {
    let req = json!({"op":"create","token":"invalid","key":"board/rejected"});
    s.fails(req, &vec![0; 128 * 1024]);
    assert_eq!(s.version_files(), 0);
}

pub fn independent_keys(s: &Stack) {
    let barrier = Barrier::new(16);
    let barrier = &barrier;
    thread::scope(|scope| {
        for i in 0..16 {
            scope.spawn(move || {
                let key = format!("board/independent-{i}");
                let value = vec![i as u8; 128 * 1024 + 17];
                barrier.wait();
                s.succeeds(json!({"op":"create","token":s.token,"key":key}), &value);
                let (r, actual) = s.call(json!({"op":"get","key":key}), &[]);
                assert_eq!(r["ok"], true, "{r}");
                assert_eq!(actual, value);
            });
        }
    });
}
