use libskrynia::ram::Ram;
use skrynia_sqlite_provider::shared;
use std::{
    sync::{Arc, mpsc},
    thread,
};

#[test]
fn abandoned_call_keeps_buffer_until_provider_finishes() {
    let ram = Arc::new(Ram::new());
    ram.truncate(4096, 4096).unwrap();
    ram.write(1, &1u64.to_le_bytes()).unwrap();
    ram.write(9, b"test").unwrap();
    ram.write_byte(0, shared::READY).unwrap();
    let (entered, ready) = mpsc::channel();
    let (release, proceed) = mpsc::channel();
    let worker = ram.clone();
    let task = thread::spawn(move || {
        shared::call(&worker, 0, 1, 4, 128, |input, _| {
            assert_eq!(input, b"test");
            entered.send(()).unwrap();
            proceed.recv().unwrap();
            Ok(b"done".to_vec())
        })
        .unwrap()
    });
    ready.recv().unwrap();
    assert_eq!(
        ram.cas1(0, shared::ACTIVE, shared::ABANDONED),
        Ok(shared::ACTIVE)
    );
    assert!(shared::call(&ram, 0, 1, 4, 128, |_, _| panic!("duplicate effect")).is_err());
    assert_eq!(ram.read_byte(0), Ok(shared::ABANDONED));
    release.send(()).unwrap();
    assert_eq!(task.join().unwrap(), 4);
    assert_eq!(ram.read_byte(0), Ok(shared::FREE));
    ram.write(1, &2u64.to_le_bytes()).unwrap();
    ram.write_byte(0, shared::READY).unwrap();
    assert!(shared::call(&ram, 0, 1, 4, 128, |_, _| panic!("stale effect")).is_err());
    assert_eq!(ram.read_byte(0), Ok(shared::READY));
    assert_eq!(
        shared::call(&ram, 0, 2, 4, 128, |_, _| Ok(vec![])).unwrap(),
        0
    );
}
