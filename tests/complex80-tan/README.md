# Binary80 complex tangent compatibility
`bash tests/complex80-tan/parity.sh target/velc` compares one C object in
pinned-musl/velc static linkage and one unchanged PIE behind either interpreter.
480,000 rows per route cover four RC settings, three PC settings, mismatched
x87/SSE rounding, DAZ/FTZ, seeded flags, errno, both raw 80-bit result lanes,
signed zeros, NaNs, noncanonical encodings and finite extremes. Floating traps
are masked. Test sampling is not an architectural proof.

Configured musl v1.2.6 narrows both lanes to binary64 in ctanhl, calls ctanh,
and widens in x87. ctanl rotates first at binary80 width and inversely rotates
after widening. The implementation uses the existing owned ctanh; no host
calls. Pinned source: src/complex/ctanl.c (2cda6502b21ec15bd77e6c1345e0770f5fbe55cb952940ca868c86497f3290cc)
and src/complex/ctanhl.c (570fc5ffdcc132efd24373704d7a434d561fccf95075837c86654bfb31355b8e);
the existing musl complex80 notice applies. Neither ABI wrapper claims
machine-checked instruction/ABI correctness or binary80 numerical precision.
For example, 2^-1200 + i(-0) maps to +0 + i(-0) for both, while true
extended complex tangent and hyperbolic tangent have a nonzero real component.
