# 0288: Native setvbuf buffer setup

**2027-01-02 · Trial not adopted: Kani's pointer model**

Compare Linux LP64 setvbuf with musl 1.2.6 `src/stdio/setvbuf.c`, with
arbitrary valid buffer extents, all mode words and all live FILE backends.
The trial source is retained at 8a38d77b; group 3 uses isastream instead.

## Cause

velc is not wrong. Kani 0.69.0 splits a pointer into 16 object bits and 48
offset bits, and pointer addition does not carry from the offset into the
object bits. `with_addr`, which velc uses for `buf + UNGET`, is such an
addition. The harness compares its result with the integer sum, for any
integer used as an address, so the two differ where the low 48 bits wrap.

Run 53286665625 failed on the buffer image and 53288259182 on its base
address.
Run 53289067090, with that check added, and the replay 53302777650 failed
only "setvbuf follows native pointer addition". In the replay both the real
and the address-only backing assertions pass on the paths that remain, and
real backing cannot wrap: its buffer starts at offset 1.

Counterexample: address-only buffer 0x0001fffffffffff8, so the integer sum
is 0x0002000000000000; flags 0xffffffff, backend `memstream::FIXED`, a
replacing mode with size at least 8 (the trace omits both words).

Run 53306609445 on AArch64 called setvbuf natively with that address in
both replacing modes: pinned musl and velc returned 0, reported capacity 8,
set line mode alike, and read into 0x2000000000000. The same run checked
this example:

```rust
fn add8(a: usize) {
    let p = core::ptr::without_provenance_mut::<u8>(a);
    kani::assert(p.with_addr(p.addr() + 8).addr() == a + 8, "adds");
}
```

It fails for any `a <= usize::MAX - 8` and for 0x0001fffffffffff8, and
passes under `a % (1 << 48) < (1 << 48) - 8`.

## Decision

The harness stays withdrawn. Excluding those addresses would narrow the
input domain, and computing the expected address by pointer addition would
repeat the model. The compile errors of the earlier runs are not refusals.

Keep the existing proof-map entry. Scope and trust remain the native
toolchain, valid caller storage with exclusive access as in `setvbuf`, and
the FILE layout in `docs/assumptions.md`.
