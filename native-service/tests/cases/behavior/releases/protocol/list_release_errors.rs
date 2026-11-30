//! Existing admin list statuses survive the release-failure fix.
use super::fixture;
use super::list_release_lock::Fake;
use super::list_release_req::call;
use skrynia_native_service::wire::{AdminRequest, Request, STATUS_ERR};

fn programs(limit: u16) -> Request {
    Request::Admin(AdminRequest::ListPrograms { after: None, limit })
}

fn versions(id: Vec<u8>) -> Request {
    Request::Admin(AdminRequest::ListVersions {
        invoke_id: id,
        after: None,
        limit: 64,
    })
}

#[test]
fn busy_and_acquire_errors_are_unchanged() {
    let (r, d, _, _, _) = fixture();
    let mut busy = Fake::new();
    busy.busy = true;
    let out = call(&r, &d, &busy, &programs(64));
    assert_eq!((out.status, out.body), (STATUS_ERR, vec![11]));
    assert_eq!((busy.acquires.get(), busy.releases.get()), (1, 0));

    let mut failed = Fake::new();
    failed.acquire_err = true;
    let out = call(&r, &d, &failed, &programs(64));
    assert_eq!((out.status, out.body), (STATUS_ERR, vec![7]));
    assert_eq!((failed.acquires.get(), failed.releases.get()), (1, 0));
}

#[test]
fn store_errors_win_over_release_failure() {
    let (r, d, _, _, _) = fixture();
    let mut l = Fake::new();
    l.release_err = true;
    let cases = [
        (versions(vec![0; 32]), 8u8),
        (versions(vec![1; 5]), 9),
        (programs(0), 1),
    ];
    for (req, code) in cases {
        let out = call(&r, &d, &l, &req);
        assert_eq!((out.status, out.body), (STATUS_ERR, vec![code]));
    }
}
