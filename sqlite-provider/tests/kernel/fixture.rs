use libskrynia::{Syscalls, boot::Kernel};
use skrynia_sqlite_provider::{Database, sql_batch};
pub(super) fn run(
    root: &std::path::Path,
    db: Database,
    batch: serde_json::Value,
    bad_range: bool,
) -> Result<Vec<u8>, String> {
    let request = serde_json::to_vec(&batch).unwrap();
    let encoded = request
        .iter()
        .map(|b| format!("\\{b:02x}"))
        .collect::<String>();
    let out = if bad_range { 65000 } else { 4096 };
    let wat = format!(
        r#"(module
        (import "syscall" "sql_batch" (func $sql (param i64 i64 i64 i64) (result i64)))
        (import "skrynia_v3_3" "write" (func $write (param i32 i64 i64) (result i64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "{encoded}")
        (func (export "skrynia_main") (param i32) (param $fd i32) (result i32)
            (local $len i64)
            (local.set $len (call $sql (i64.const 0) (i64.const {length}) (i64.const {out}) (i64.const 4096)))
            (drop (call $write (local.get $fd) (i64.const {out}) (local.get $len)))
            (i32.const 0)))"#,
        length = request.len()
    );
    let fixture = tempfile::tempdir_in(root).unwrap();
    let p = fixture.path();
    std::fs::create_dir(p.join("op")).unwrap();
    std::fs::create_dir(p.join("user")).unwrap();
    std::fs::write(p.join("root.wasm"), wat::parse_str(wat).unwrap()).unwrap();
    let kernel = Kernel::start_with_syscalls(
        &p.join("root.wasm"),
        &p.join("op"),
        &p.join("user"),
        Syscalls::optimized([sql_batch(db).unwrap()]).unwrap(),
    )?;
    kernel.invoke(b"").map_err(|e| format!("{e:?}"))
}
