(module
 (import "its" "memory" (memory 1))
 (func (export "mark") (param $at i32) (param $length i32) (result i64)
  (local $m0 i64) (local $m1 i64) (local $m2 i64) (local $m3 i64) (local $end i32)
  (local.set $m0 (i64.const 0x243F6A8885A308D3)) (local.set $m1 (i64.const 0x13198A2E03707344)) (local.set $m2 (i64.const 0xA4093822299F31D0)) (local.set $m3 (i64.const 0x082EFA98EC4E6C89))
  (local.set $end (i32.add (local.get $at) (local.get $length)))
  (block $done
   (loop $next
    (br_if $done (i32.ge_u (local.get $at) (local.get $end)))
    (local.set $m0 (i64.rotl (i64.mul (i64.xor (local.get $m0) (i64.load offset=0 (local.get $at))) (i64.const 0x9E3779B97F4A7C15)) (i64.const 29)))(local.set $m1 (i64.rotl (i64.mul (i64.xor (local.get $m1) (i64.load offset=8 (local.get $at))) (i64.const 0x9E3779B97F4A7C15)) (i64.const 29)))(local.set $m2 (i64.rotl (i64.mul (i64.xor (local.get $m2) (i64.load offset=16 (local.get $at))) (i64.const 0x9E3779B97F4A7C15)) (i64.const 29)))(local.set $m3 (i64.rotl (i64.mul (i64.xor (local.get $m3) (i64.load offset=24 (local.get $at))) (i64.const 0x9E3779B97F4A7C15)) (i64.const 29)))
    (local.set $at (i32.add (local.get $at) (i32.const 32)))
    (br $next)))
  (local.set $m0 (i64.xor (i64.mul (local.get $m0) (i64.const 0xBF58476D1CE4E5B9)) (i64.rotl (local.get $m1) (i64.const 17))))
  (local.set $m0 (i64.xor (i64.mul (local.get $m0) (i64.const 0x94D049BB133111EB)) (i64.rotl (local.get $m2) (i64.const 31))))
  (local.set $m0 (i64.xor (i64.mul (local.get $m0) (i64.const 0xBF58476D1CE4E5B9)) (i64.rotl (local.get $m3) (i64.const 47))))
  (i64.mul (i64.xor (local.get $m0) (i64.shr_u (local.get $m0) (i64.const 32))) (i64.const 0x94D049BB133111EB))))
