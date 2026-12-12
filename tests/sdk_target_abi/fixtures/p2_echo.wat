;; Direct-ABI interpreter-style echo guest: fixed kernel imports only,
;; `skrynia_main(input_fd, output_fd)`; no callback import.
(module
  (import "skrynia_v3_3" "read" (func $read (param i32 i64 i64) (result i64)))
  (import "skrynia_v3_3" "write" (func $write (param i32 i64 i64) (result i64)))
  (memory (export "memory") 1)
  (func (export "skrynia_main") (param $in i32) (param $out i32) (result i32)
    (local $n i64)
    (block $exit
      (loop $echo
        (local.set $n (call $read (local.get $in) (i64.const 0) (i64.const 1024)))
        (if (i64.le_s (local.get $n) (i64.const 0)) (then (br $exit)))
        (drop (call $write (local.get $out) (i64.const 0) (local.get $n)))
        (br $echo)))
    (i32.const 0)))
