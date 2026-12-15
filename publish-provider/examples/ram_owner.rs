//! Disposable host fixture for the real provider container smoke test.
use libskrynia::ram::Ram;
use std::path::Path;

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    assert_eq!(args.len(), 2);
    let ram = Ram::create_named(Path::new(&args[0])).unwrap();
    ram.truncate(32768, 32768).unwrap();
    for base in [0, 8192, 16384, 24576] {
        ram.write(base + 1, &1u64.to_le_bytes()).unwrap();
        ram.write(base + 9, args[1].as_bytes()).unwrap();
        ram.write_byte(base, skrynia_ram_ffi::READY).unwrap();
    }
    println!("READY");
    loop {
        std::thread::park();
    }
}
