use serde_json::{Value, json};
use skrynia_grant_model::{Error, ObjectMeta, Operation, Random, Result, State, digest};
use skrynia_grant_wire::{
    Body, Change, FrameError, MAX_HEADER, Request, decode, decode_header, encode, plan, plan_body,
};
use std::collections::BTreeMap;

#[derive(Default)]
struct Entropy(u64);
impl Random for Entropy {
    fn fill(&mut self, bytes: &mut [u8]) -> Result<()> {
        self.0 += 1;
        bytes.fill(0);
        bytes[..8].copy_from_slice(&self.0.to_le_bytes());
        Ok(())
    }
}

fn unpack(frame: &[u8]) -> (Value, &[u8]) {
    let n = u32::from_le_bytes(frame[..4].try_into().unwrap()) as usize;
    (
        serde_json::from_slice(&frame[4..4 + n]).unwrap(),
        &frame[4 + n..],
    )
}

#[test]
fn exact_frames_and_no_nonobject_payloads() {
    let raw = encode(
        &json!({"v":1,"op":"create","token":"test","key":"a"}),
        b"\x00\xff",
    )
    .unwrap();
    let (req, body) = decode(&raw).unwrap();
    assert!(matches!(req, Request::Create { .. }));
    assert_eq!(body, b"\x00\xff");
    for h in [
        json!({"v":1,"op":"get","key":"a","token":"extra"}),
        json!({"v":1,"op":"admin"}),
        json!({"v":1,"op":"delegate","token":"t","maxBytes":2}),
        json!({"v":1,"op":"delegate","token":"t","maxBytes":3000,"maxObjects":1}),
        json!({"v":1,"op":"delegate","token":"t","locations":"*","maxBytes":3000,"maxObjects":1}),
        json!({"v":1,"op":"create","token":"t","key":"a","ifSha256":null}),
    ] {
        assert!(matches!(
            decode(&encode(&h, &[]).unwrap()),
            Err(FrameError::Invalid)
        ));
    }
    let get = encode(&json!({"v":1,"op":"get","key":"a"}), b"extra").unwrap();
    assert!(matches!(decode(&get), Err(FrameError::Invalid)));
    assert!(matches!(
        decode(&[255, 255, 255, 255]),
        Err(FrameError::Invalid)
    ));
    assert!(matches!(
        decode(&encode(&json!({"v":2,"op":"get","key":"a"}), &[]).unwrap()),
        Err(FrameError::UnsupportedVersion)
    ));
}

#[test]
fn wire_transaction_plan_and_public_read() {
    let mut entropy = Entropy::default();
    let mut state = State::default();
    let root = state.startup(&mut entropy).unwrap().unwrap();
    let root_user = state
        .issue_credential(&root.id, &root.issuer_token, &mut entropy)
        .unwrap();
    let mut objects = BTreeMap::<String, Vec<u8>>::new();
    let mut call = |header: Value, body: &[u8], commit: bool| {
        let raw = encode(&header, body).unwrap();
        let (req, body) = decode(&raw).unwrap();
        let p = plan(&state, req, body, &mut entropy, |k| {
            Ok(objects.get(k).cloned())
        })
        .unwrap();
        let (h, data) = unpack(&p.reply);
        let data = data.to_vec();
        if let Some((candidate, change)) = p.mutation {
            assert_eq!(h["ok"], true);
            if commit {
                match change {
                    Change::Put { key, bytes } => {
                        objects.insert(key, bytes);
                    }
                    Change::Delete { key } => {
                        objects.remove(&key);
                    }
                    Change::Metadata => (),
                    Change::Revoke {
                        removed_subscriptions,
                    } => assert!(removed_subscriptions.is_empty()),
                    Change::PutStaged { .. } => panic!("buffered plan returned staged change"),
                }
                state = candidate;
            }
        }
        (h, data)
    };
    let (child, _) = call(
        json!({"v":1,"op":"delegate","token":root_user.user_token,
        "locations":"feedback.*","operations":["create"],"maxBytes":3000,"maxObjects":1}),
        &[],
        true,
    );
    let id = child["result"]["id"].as_str().unwrap();
    let issuer = child["result"]["issuerToken"].as_str().unwrap();
    let (issued, _) = call(
        json!({"v":1,"op":"issueToken","token":issuer,"id":id}),
        &[],
        true,
    );
    let token = issued["result"]["userToken"].as_str().unwrap();
    let create = json!({"v":1,"op":"create","token":token,"key":"feedback.x"});
    let (uncommitted, _) = call(create.clone(), b"not committed", false);
    assert_eq!(uncommitted["ok"], true);
    let (missing, _) = call(json!({"v":1,"op":"get","key":"feedback.x"}), &[], true);
    assert_eq!(missing["error"], "object_not_found");
    let (written, _) = call(create, b"hello", true);
    assert_eq!(written["result"]["sha256"], digest(b"hello"));
    let (read, data) = call(json!({"v":1,"op":"get","key":"feedback.x"}), &[], true);
    assert_eq!(read["result"]["bytes"], 5);
    assert_eq!(data, b"hello");
    let (head, data) = call(json!({"v":1,"op":"head","key":"feedback.x"}), &[], true);
    assert_eq!(head["result"], read["result"]);
    assert!(data.is_empty());
    let (denied, _) = call(
        json!({"v":1,"op":"modify","token":token,"key":"feedback.x"}),
        b"bad",
        true,
    );
    assert_eq!(denied["error"], "grant_operation_forbidden");
    let (quota, _) = call(
        json!({"v":1,"op":"create","token":token,"key":"feedback.y"}),
        b"x",
        true,
    );
    assert_eq!(quota["error"], "grant_quota_exceeded");
    let (view, _) = call(
        json!({"v":1,"op":"inspect","token":token,"id":id}),
        &[],
        true,
    );
    assert_eq!(view["result"]["usage"], json!({"bytes":2565,"objects":1}));
    let (revoked, _) = call(
        json!({"v":1,"op":"revokeGrant","token":issuer,"id":id}),
        &[],
        true,
    );
    assert_eq!(revoked["ok"], true);
    let (denied, _) = call(
        json!({"v":1,"op":"create","token":token,"key":"feedback.y"}),
        b"x",
        true,
    );
    assert_eq!(denied["error"], "invalid_grant_user_token");
    let (retained, data) = call(json!({"v":1,"op":"get","key":"feedback.x"}), &[], true);
    assert_eq!(retained["ok"], true);
    assert_eq!(data, b"hello");
}

#[test]
fn authoritative_read_mismatch_is_not_missing_or_success() {
    let mut r = Entropy::default();
    let mut state = State::default();
    let root = state.startup(&mut r).unwrap().unwrap();
    let token = state
        .issue_credential(&root.id, &root.issuer_token, &mut r)
        .unwrap();
    state.create(&token.user_token, "x", b"right").unwrap();
    for bytes in [None, Some(b"wrong".to_vec())] {
        let p = plan(
            &state,
            Request::Get { key: "x".into() },
            &[],
            &mut r,
            |_| Ok(bytes),
        )
        .unwrap();
        assert_eq!(unpack(&p.reply).0["error"], "internal");
        assert!(p.mutation.is_none());
    }
    let p = plan(
        &state,
        Request::Get { key: "x".into() },
        &[],
        &mut r,
        |_| Err(Error::InvalidState),
    )
    .unwrap();
    assert_eq!(unpack(&p.reply).0["error"], "internal");
}

#[test]
fn push_operations_reserved_for_actual_shared_handler() {
    let mut r = Entropy::default();
    let state = State::default();
    let raw = encode(&json!({"v":1,"op":"vapid"}), &[]).unwrap();
    let (req, body) = decode(&raw).unwrap();
    assert!(req.is_push());
    assert!(plan(&state, req, body, &mut r, |_| panic!("not an object read")).is_none());
}

#[test]
fn header_only_decode_and_staged_plan() {
    let raw = encode(
        &json!({"v":1,"op":"create","token":"t","key":"a"}),
        b"streamed body",
    )
    .unwrap();
    let n = u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    assert!(matches!(
        decode_header(&raw[4..4 + n]),
        Ok(Request::Create { .. })
    ));
    assert!(matches!(
        decode_header(&vec![b' '; MAX_HEADER + 1]),
        Err(FrameError::TooLarge)
    ));
    let mut entropy = Entropy::default();
    let mut state = State::default();
    let root = state.startup(&mut entropy).unwrap().unwrap();
    let token = state
        .issue_credential(&root.id, &root.issuer_token, &mut entropy)
        .unwrap();
    let staged = "user/grant-service/staging/one".to_string();
    let p = plan_body(
        &state,
        Request::Create {
            token: token.user_token.clone(),
            key: "a".into(),
        },
        Body::Staged {
            staged: staged.clone(),
            meta: ObjectMeta {
                bytes: 3,
                sha256: digest(b"abc"),
            },
        },
        &mut entropy,
        |_| Ok(None),
    )
    .unwrap();
    let (h, body) = unpack(&p.reply);
    assert_eq!(h["result"]["sha256"], digest(b"abc"));
    assert!(body.is_empty());
    match p.mutation.unwrap().1 {
        Change::PutStaged { key, staged: got } => {
            assert_eq!(key, "a");
            assert_eq!(got, staged);
        }
        _ => panic!("expected staged change"),
    }
    let rejected = plan_body(
        &state,
        Request::List {
            token: token.user_token,
            locations: "*".into(),
            limit: None,
            after: None,
        },
        Body::Staged {
            staged,
            meta: ObjectMeta {
                bytes: 0,
                sha256: digest(b""),
            },
        },
        &mut entropy,
        |_| Ok(None),
    )
    .unwrap();
    assert_eq!(unpack(&rejected.reply).0["error"], "invalid_request");
    assert!(rejected.mutation.is_none());
}

#[test]
fn delegate_limits_are_positive_safe_integers() {
    let mut entropy = Entropy::default();
    let mut state = State::default();
    let root = state.startup(&mut entropy).unwrap().unwrap();
    let token = state
        .issue_credential(&root.id, &root.issuer_token, &mut entropy)
        .unwrap();
    let delegate = |bytes, objects| Request::Delegate {
        token: token.user_token.clone(),
        locations: "x.*".into(),
        operations: vec![Operation::Create],
        max_bytes: bytes,
        max_objects: objects,
    };
    for (bytes, objects) in [
        (0, 1),
        (1, 0),
        (9_007_199_254_740_992, 1),
        (1, 9_007_199_254_740_992),
    ] {
        let p = plan(&state, delegate(bytes, objects), &[], &mut entropy, |_| {
            Ok(None)
        })
        .unwrap();
        assert_eq!(
            unpack(&p.reply).0["error"],
            "invalid_grant_limits",
            "maxBytes {bytes} maxObjects {objects}"
        );
        assert!(p.mutation.is_none());
    }
    let p = plan(&state, delegate(1, 1), &[], &mut entropy, |_| Ok(None)).unwrap();
    assert_eq!(unpack(&p.reply).0["ok"], true);
    assert!(p.mutation.is_some());
}
