# Verify selection of the read-only path literal

**2027-01-01 · Trial**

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
