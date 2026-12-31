use super::*;

#[test]
fn only_committed_writes_become_public() {
    let mut s = Service::new();
    let (_, _, token) = child(&mut s);
    let create = json!({"v":1,"op":"create","token":token,"key":"feedback.x"});
    let get = json!({"v":1,"op":"get","key":"feedback.x"});
    let (uncommitted, _) = s.call(create.clone(), b"not committed", false);
    assert_eq!(uncommitted["ok"], true);
    let (missing, _) = s.call(get.clone(), &[], true);
    assert_eq!(missing["error"], "object_not_found");
    let (written, _) = s.call(create, b"hello", true);
    assert_eq!(written["result"]["sha256"], digest(b"hello"));
    let (read, data) = s.call(get, &[], true);
    assert_eq!(read["result"]["bytes"], 5);
    assert_eq!(data, b"hello");
    let (head, data) = s.call(json!({"v":1,"op":"head","key":"feedback.x"}), &[], true);
    assert_eq!(head["result"], read["result"]);
    assert!(data.is_empty());
}
