use super::*;

#[test]
fn private_state_roundtrip_and_reject_orphan_or_invalid_metadata() {
    let mut f = Fixture::new();
    let (g, t) = f.root_child("x.*", &Operation::ALL, 100_000, 100);
    f.state.create(&t.user_token, "x.a", b"data").unwrap();
    let raw = serde_json::to_value(&f.state).unwrap();
    let restored: State = serde_json::from_value(raw.clone()).unwrap();
    restored.validate().unwrap();
    assert_eq!(
        restored.inspect(&g.id, &t.user_token),
        f.state.inspect(&g.id, &t.user_token)
    );
    let public = serde_json::to_string(&restored.inspect(&g.id, &t.user_token).unwrap()).unwrap();
    assert!(!public.contains(&g.issuer_token) && !public.contains(&t.user_token));
    let mut broken = raw.clone();
    broken["grants"][&g.id]["parent"] = serde_json::json!("nonexistent");
    let invalid: State = serde_json::from_value(broken).unwrap();
    assert_eq!(invalid.validate(), Err(Error::InvalidState));
    let mut broken = raw;
    broken["objects"]["x.a"]["sha256"] = serde_json::json!("invalid");
    let invalid: State = serde_json::from_value(broken).unwrap();
    assert_eq!(invalid.validate(), Err(Error::InvalidState));
}

#[test]
fn persisted_state_requires_the_directory_index() {
    let mut raw = serde_json::to_value(State::default()).unwrap();
    raw.as_object_mut().unwrap().remove("directories");
    assert!(serde_json::from_value::<State>(raw).is_err());
}
