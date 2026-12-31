use super::*;

#[test]
fn denials_are_named_and_revocation_retains_objects() {
    let mut s = Service::new();
    let (id, issuer, token) = child(&mut s);
    let write = |op, key| json!({"v":1,"op":op,"token":token,"key":key});
    s.call(write("create", "feedback.x"), b"hello", true);
    let (denied, _) = s.call(write("modify", "feedback.x"), b"bad", true);
    assert_eq!(denied["error"], "grant_operation_forbidden");
    let (quota, _) = s.call(write("create", "feedback.y"), b"x", true);
    assert_eq!(quota["error"], "grant_quota_exceeded");
    let inspect = json!({"v":1,"op":"inspect","token":token,"id":id});
    let (view, _) = s.call(inspect, &[], true);
    assert_eq!(view["result"]["usage"], json!({"bytes":2565,"objects":1}));
    let revoke = json!({"v":1,"op":"revokeGrant","token":issuer,"id":id});
    assert_eq!(s.call(revoke, &[], true).0["ok"], true);
    let (denied, _) = s.call(write("create", "feedback.y"), b"x", true);
    assert_eq!(denied["error"], "invalid_grant_user_token");
    let (kept, data) = s.call(json!({"v":1,"op":"get","key":"feedback.x"}), &[], true);
    assert_eq!(kept["ok"], true);
    assert_eq!(data, b"hello");
}
