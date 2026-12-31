use super::*;

pub fn reads_and_one_winning_cas(s: &Stack) {
    let hash = s.metadata.head("board/a").unwrap().sha256;
    let barrier = Barrier::new(24);
    let read = || {
        barrier.wait();
        let (r, bytes) = s.call(json!({"op":"get","key":"board/a"}), &[]);
        assert_eq!(r["ok"], true, "{r}");
        assert!(bytes == DATA || bytes == b"replacement");
    };
    let modify = || {
        barrier.wait();
        let req = json!({"op":"modify","token":s.token,"key":"board/a","ifSha256":hash});
        s.call(req, b"replacement").0
    };
    let results: Vec<_> = thread::scope(|scope| {
        for _ in 0..16 {
            scope.spawn(read);
        }
        let writers: Vec<_> = (0..8).map(|_| scope.spawn(modify)).collect();
        writers.into_iter().map(|t| t.join().unwrap()).collect()
    });
    let (won, lost): (Vec<_>, Vec<_>) = results.iter().partition(|r| r["ok"] == true);
    assert_eq!(won.len(), 1, "{results:?}");
    for r in lost {
        assert_eq!(r["error"], "content_mismatch", "{r}");
    }
}
