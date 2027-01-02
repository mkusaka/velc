# 0288: Native setvbuf buffer setup

**2027-01-02 · Trial not adopted**

Compare Linux LP64 setvbuf with musl 1.2.6 `src/stdio/setvbuf.c`, using
the shipped entry, arbitrary valid buffer extents, all mode words and all
live FILE backends, plus real uninitialized backing that stays untouched. A
wrong body that skips line setup on a wide memory stream must reach the named
line-byte assertion.

Run 53284180579 stopped at a Verus `real` binding collision; later trials
needed an explicit `u8` pointer type and an unsafe block. Those compile
failures are not refusals. Run 53286665625 passed the other five harnesses
and all 14 expected refusals but failed on the buffer image, and 53288259182
on the replacement address. The source is retained at 8a38d77b; group 3 uses
isastream instead.

## Cause

velc is not wrong. Kani 0.69.0 uses 16 object bits and 48 offset bits in a
pointer, and pointer addition does not carry from the offset into the object
bits. `with_addr`, used for `buf + UNGET`, is such an addition. The harness
compared it with the integer sum, for any integer used as an address.

Run 53289067090 and the x86-64 replay 53302777650 failed only "setvbuf
follows native pointer addition". The real and address-only backing
assertions pass on the remaining paths; real backing starts at offset 1 and
cannot wrap.

Counterexample: buffer 0x0001fffffffffff8, address-only since no real
backing has these low bits; integer sum 0x0002000000000000; flags
0xffffffff, backend `memstream::FIXED`, a replacing mode and size at least 8
(the trace omits both words).

Run 53306609445 on AArch64 called setvbuf natively with that address in both
replacing modes: pinned musl and velc returned 0, reported capacity 8, set
line mode alike, and read into 0x2000000000000. It also ran this example:

```rust
fn add8(a: usize) {
    let p = core::ptr::without_provenance_mut::<u8>(a);
    kani::assert(p.with_addr(p.addr() + 8).addr() == a + 8, "adds");
}
```

The harness over all `a <= usize::MAX - 8` fails, as does the witness
0x0001fffffffffff8; under `a % (1 << 48) < (1 << 48) - 8` it passes.

## Decision

The harness stays withdrawn. Excluding those addresses would narrow the
domain. Expecting the result of pointer addition, as musl writes it, was not
tried: it would share the model's wrap and leave the address unchecked.

Keep the existing proof-map entry. Scope and trust remain the native
toolchain, valid caller storage with exclusive access as in `setvbuf`, and
the FILE layout in `docs/assumptions.md`.
