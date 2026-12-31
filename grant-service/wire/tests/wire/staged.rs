use super::*;

const STAGED: &str = "user/grant-service/staging/one";

fn body(bytes: &[u8]) -> Body<'static> {
    Body::Staged {
        staged: STAGED.into(),
        meta: ObjectMeta {
            bytes: bytes.len() as u64,
            sha256: digest(bytes),
        },
    }
}

#[test]
fn staged_create_plans_the_staged_file() {
    let mut entropy = Entropy::default();
    let (state, token) = root(&mut entropy);
    let key = "a".into();
    let create = Request::Create(ObjectWrite { token, key });
    let p = plan_body(&state, create, body(b"abc"), &mut entropy, |_| Ok(None)).unwrap();
    let (h, body) = unpack(&p.reply);
    assert_eq!(h["result"]["sha256"], digest(b"abc"));
    assert!(body.is_empty());
    match p.mutation.unwrap().1 {
        Change::PutStaged { key, staged } => {
            assert_eq!(key, "a");
            assert_eq!(staged, STAGED);
        }
        _ => panic!("expected staged change"),
    }
}

#[test]
fn staged_body_is_refused_for_reads() {
    let mut entropy = Entropy::default();
    let (state, token) = root(&mut entropy);
    let list = Request::List(Listing {
        token,
        locations: "*".into(),
        limit: None,
        after: None,
    });
    let p = plan_body(&state, list, body(b""), &mut entropy, |_| Ok(None)).unwrap();
    assert_eq!(unpack(&p.reply).0["error"], "invalid_request");
    assert!(p.mutation.is_none());
}
