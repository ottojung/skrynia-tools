//! LIST_* release failure maps to IO7 once; success path is unchanged.
use super::fixture;
use super::list_release_lock::Fake;
use super::list_release_req::call;
use skrynia_native_service::wire::{AdminRequest, Request, STATUS_ERR, STATUS_OK};

fn programs() -> Request {
    Request::Admin(AdminRequest::ListPrograms {
        after: None,
        limit: 64,
    })
}

fn versions(id: Vec<u8>) -> Request {
    Request::Admin(AdminRequest::ListVersions {
        invoke_id: id,
        after: None,
        limit: 64,
    })
}

#[test]
fn list_programs_release_failure_is_io7_once() {
    let (r, d, _, _, _) = fixture();
    let mut l = Fake::new();
    l.release_err = true;
    let out = call(&r, &d, &l, &programs());
    assert_eq!((out.status, out.body), (STATUS_ERR, vec![7]));
    assert_eq!((l.acquires.get(), l.releases.get()), (1, 1));
}

#[test]
fn list_versions_release_failure_is_io7_once() {
    let (r, d, _, _, id) = fixture();
    let mut l = Fake::new();
    l.release_err = true;
    let out = call(&r, &d, &l, &versions(id));
    assert_eq!((out.status, out.body), (STATUS_ERR, vec![7]));
    assert_eq!((l.acquires.get(), l.releases.get()), (1, 1));
}

#[test]
fn good_release_keeps_both_list_successes() {
    let (r, d, _, _, id) = fixture();
    let l = Fake::new();
    assert_eq!(call(&r, &d, &l, &programs()).status, STATUS_OK);
    assert_eq!(call(&r, &d, &l, &versions(id)).status, STATUS_OK);
    assert_eq!(l.releases.get(), 2);
}
