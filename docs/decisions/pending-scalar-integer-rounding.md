# Compare the scalar integer-rounding entries to their one-instruction boundaries

**2027-01-01 · Trial**

Keep the C sections and the native instruction sequences. Verify the eight
Arm integer-rounding adapters and the four x86-64 `lrint` adapters. The
x86-64 `lround` path through software rounding and CVTT stays outside this
change. The specification decodes a finite operand as an exact dyadic
rational, applies an integer rounding mode, and distinguishes Arm signed
saturation from SSE's masked-invalid indefinite integer. Subnormal input
flushing is allowed where the mode can do it. AArch64 `lrint` composes the
FRINTX result with FCVTZS; `lround` calls FCVTAS alone.

H3 and H4 name only the one-instruction bodies on their own CPU. These are
value relations on return, not a model of which FPCR or MXCSR setting is
active, status flags, traps or NaN payload selection. The verified adapters
compose the relations without assuming another instruction or changing an
input convention. The `tests/math-edges` callers exercise the same entries.

A pinned x86-64 single-file trial (53146060898) accepted the external leaf and
sectioned C wrapper, emitted identical Verus/rustc objects, and rejected a
zero result at the wrapper's postcondition. The native whole entries have
analogous postcondition-only wrong versions. Qualification of the complete
slice, including both native object comparisons, follows separately.
The first full construction matched Rust patterns against a Verus `int` in
the mode selector and failed type checking on both targets. The selector
now has a finite `u8` mode tag. Those compilation failures do not count as
wrong-version refusals. The next x86-64 build stopped at the reviewed
cosh-source hash. The binary arithmetic used by that certificate is
unchanged; the hash is refreshed for the scalar rounding additions.
