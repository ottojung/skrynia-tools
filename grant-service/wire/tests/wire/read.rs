use super::*;

#[test]
fn authoritative_read_mismatch_is_not_missing_or_success() {
    let mut r = Entropy::default();
    let (mut state, token) = root(&mut r);
    state.create(&token, "x", b"right").unwrap();
    for bytes in [
        Ok(None),
        Ok(Some(b"wrong".to_vec())),
        Err(Error::InvalidState),
    ] {
        let get = Request::Get(Object { key: "x".into() });
        let p = plan(&state, get, &[], &mut r, |_| bytes).unwrap();
        assert_eq!(unpack(&p.reply).0["error"], "internal");
        assert!(p.mutation.is_none());
    }
}
