;; Direct-ABI child echo guest: imports the fixed kernel `read`/`write`
;; against its own private memory and copies input_fd to output_fd in
;; 4096-byte chunks. No callback import exists.
(module
  (import "skrynia_v3_3" "read" (func $read (param i32 i64 i64) (result i64)))
  (import "skrynia_v3_3" "write" (func $write (param i32 i64 i64) (result i64)))
  (memory (export "memory") 1)
  (func (export "skrynia_main") (param $in i32) (param $out i32) (result i32)
    (local $n i64) (local $done i64)
    (block $exit
      (loop $echo
        (local.set $n (call $read (local.get $in) (i64.const 0) (i64.const 4096)))
        (if (i64.le_s (local.get $n) (i64.const 0)) (then (br $exit)))
        (local.set $done (i64.const 0))
        (block $wdone
          (loop $w
            (br_if $wdone (i64.ge_u (local.get $done) (local.get $n)))
            (local.set $done (i64.add (local.get $done)
              (call $write (local.get $out) (local.get $done)
                (i64.sub (local.get $n) (local.get $done)))))
            (br $w)))
        (br $echo)))
    (i32.const 0)))
