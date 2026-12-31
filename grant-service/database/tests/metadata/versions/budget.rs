use super::*;

#[test]
fn staging_budget_bounds_concurrent_reservations() {
    let (f, names) = budgeted();
    let start = Barrier::new(2);
    let reserve = |name: &str| {
        start.wait();
        Metadata::new(f.db.clone()).reserve_upload_bytes(name, 0, 60)
    };
    let reserve = &reserve;
    let results = thread::scope(|scope| {
        let tasks = names
            .each_ref()
            .map(|name| scope.spawn(move || reserve(name)));
        tasks.map(|t| t.join().unwrap())
    });
    let won = usize::from(results[1].is_ok());
    assert_eq!(results[won], Ok(()));
    assert_eq!(results[1 - won], Err(Error::Busy));
    assert_eq!(charged(&f).0, 60);
    let m = &f.metadata;
    m.reserve_upload_bytes(&names[1 - won], 0, 40).unwrap();
    assert_eq!(charged(&f).0, 100);
    assert_eq!(m.configure_staging(99, 2), Err(Error::Busy));
    m.reserve_upload_bytes(&names[won], 0, 10).unwrap(); // no shrinking
    assert_eq!(charged(&f).0, 100);
}
