use super::*;

const A: &str = "https://push.example.com/a";
const B: &str = "https://push.example.com/b";

fn child(f: &mut F) -> (String, String) {
    let spec = GrantSpec {
        locations: "alice/*".into(),
        operations: vec![Operation::Subscribe],
        max_bytes: 6144,
        max_objects: 1,
    };
    let g = f.grants.create_grant(&f.token, spec, &mut f.r).unwrap();
    let user = f
        .grants
        .issue_credential(&g.id, &g.issuer_token, &mut f.r)
        .unwrap();
    (g.id, user.user_token)
}

#[test]
fn subscription_scope_and_quota() {
    let mut f = F::new();
    let c = PushConfig::default();
    let (id, token) = child(&mut f);
    f.token = token.clone();
    let used = |f: &F| f.grants.inspect(&id, &token).unwrap().usage.bytes;
    assert_eq!(
        f.add("bob/*", A, None, &c).unwrap_err_name(),
        "location_not_authorized"
    );
    let a = f.add("alice/*", A, None, &c).unwrap();
    assert_eq!(used(&f), 6144);
    assert_eq!(
        f.add("alice/a", B, None, &c).unwrap_err_name(),
        "grant_quota_exceeded"
    );
    f.push.validate(&f.grants).unwrap();
    f.push
        .unsubscribe(&mut f.grants, &a.id, &a.capability)
        .unwrap();
    assert_eq!(used(&f), 2048);
    f.push.validate(&f.grants).unwrap();
}
