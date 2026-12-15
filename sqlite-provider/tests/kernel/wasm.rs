pub(super) fn module(length: usize) -> String {
    format!(
        r#"(module
        (import "syscall" "sql_batch" (func $sql (param i64 i64 i64 i64) (result i64)))
        (import "skrynia_v3_3" "write" (func $write (param i32 i64 i64) (result i64)))
        (memory (export "memory") 1)
        (func (export "skrynia_main") (param i32) (param $fd i32) (result i32)
            (i64.store (i32.const 0) (call $sql (i64.const 0) (i64.const 1) (i64.const {}) (i64.const 4096)))
            (drop (call $write (local.get $fd) (i64.const 0) (i64.const 8)))
            (i32.const 0)))"#,
        length
    )
}
