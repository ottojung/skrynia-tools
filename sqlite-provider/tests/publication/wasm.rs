pub(super) fn module(request: &[u8], bad_range: bool) -> Vec<u8> {
    let encoded = request
        .iter()
        .map(|b| format!("\\{b:02x}"))
        .collect::<String>();
    let out = if bad_range { 65000 } else { 4096 };
    wat::parse_str(format!(
        r#"(module
        (import "syscall" "sql_publication" (func $call (param i64 i64 i64 i64) (result i64)))
        (import "skrynia_v3_3" "write" (func $write (param i32 i64 i64) (result i64)))
        (memory (export "memory") 1)
        (data (i32.const 0) "{encoded}")
        (func (export "skrynia_main") (param i32) (param $fd i32) (result i32)
            (local $len i64)
            (local.set $len (call $call (i64.const 0) (i64.const {length}) (i64.const {out}) (i64.const 4096)))
            (drop (call $write (local.get $fd) (i64.const {out}) (local.get $len)))
            (i32.const 0)))"#, length = request.len()
    )).unwrap()
}
