# 0190: Verify selection of the read-only path literal

**2027-01-01 · Adopted**

`literal` selects one immutable static pair and proves the slash/dot byte
and terminating zero of the actual operand. O5 is only Rust's conversion
of that exact borrowed static pair to a raw pointer. It grants no write
permission and makes no cross-call address-identity claim. The C entry ABI,
weak basename alias, and all nonliteral routes are unchanged.

A first x86-64 trial could not establish the view of the opaque byte-string
literal at the `literal` postcondition (53195868106). Use a typed, promoted
array expression and prove its view by extensional equality. The clean
body and swapped-array control then separated, and every core profile
matched the base bytes (53196848989). The native control also advances the
actual pointer by one within the pair and must fail the first-byte check.

Only safety is in scope: the proof map changes three names and five
name/CPU rows. The AArch64 `dirname` row retains its block-mask boundary.

The old step-124 coverage gate rejected its unrelated `copysign` anchor
(53197447320). After merging the repaired base `c9110769`, x86-64 core
verification and Verus/rustc parity passed (53198942647); the focused proof
control passed (53200486227). AArch64 core verification, Verus/rustc
parity and the proof control passed in 53198931837.

Against `c9110769`, the whole product was byte-identical: all 112 Arm
unit objects and 13 packaged paths, and all 222 paths in each x86-64
profile (default, SSE2, AVX2 and direct). Assembly checks and all 100 native
literal cases per CPU passed; the advanced pointer was rejected at the
byte check (53198931837, 53198936530). The AArch64 job's final smoke build
used an x86-only guard setup and could not compile. Re-running the same
corpus with `mmap`/`mprotect` guard setup on AArch64 matched musl exactly
(21,786,368 bytes, 53200041615), as did the native x86-64 smoke test
(53198936530). Plain Cargo and negatives passed (53198948872, 53198954254).
