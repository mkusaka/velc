# Check the scalar loads, stream loan and capability cache

## Trial

- `velc-mem::compare`: execute the shipped Rust wrappers with digest-bound
  models of the assembly byte and unaligned XOR loads on both targets.
  The byte load uses initialized three-byte objects, either side and
  every offset. The 2-, 4- and 8-byte reads use initialized 4-, 6- and
  10-byte objects, offsets 0–2 and every lane. Each region uses either
  identical or separate objects. The native `core/one_byte` and
  `core/odd2_4_8` receipts are separate hardware tests of these leaves.
  Flip a bit in the model for each wrong version, keeping the wrapper exact.
- x86-64 `remembered` and `remember`: execute the shipped atomic load and
  store for one thread. Model an arbitrary processor level ceiling 0–2 and
  every legal cache value (plus 255 before selection). Check the return
  clause and the store effect. A wrong load flips an out-of-range bit; a
  wrong store does nothing. This does not check the CPU feature probe or
  what another thread sees.
- `stdio::Stream::buffer`: one borrowed stream, a live initialized buffer
  with eight prefix bytes and capacity 0–4, inactive or writing, and any
  byte for one buffered put. Compare capacity, mode, unread count, pending
  count and room before the loan and again after the loan ends. A wrong
  loan clears the capacity on entry. This does not cover the ghost rights,
  unread or pending contents in general, other stream modes or locking.

No fixture adds an explicit unwind limit; none of these calls needs a loop
in its exercised path. The clause comparison also checks a requires-only
cache contract, separately from its executable effect. The scalar models
are not direct Kani execution of the hardware instructions.

## Evidence

Local clause and assembly binding checks passed. Native results pending.
