//! Containment and nonregular-source regression.
mod fifo;
mod support;
use support::{Fixture, code};

#[test]
fn rejects_fifo_source_without_blocking() {
    let f = Fixture::start();
    std::fs::create_dir_all(f.disk.join("apps")).unwrap();
    fifo::mkfifo(&f.disk.join("apps/fifo.txt"));
    std::thread::scope(|scope| {
        let (tx, rx) = std::sync::mpsc::channel();
        let fixture = &f;
        scope.spawn(move || tx.send(code(fixture, "publish", b"apps/fifo.txt")).unwrap());
        assert_eq!(
            rx.recv_timeout(std::time::Duration::from_secs(2)).unwrap(),
            3
        );
    });
}
