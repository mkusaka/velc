# 0159: State the C sign and finiteness results

**2027-01-01 · Adopted**

C's `signbit` observes the representation's sign even for zero and NaN;
`isfinite` is true for zero, subnormal and normal values only. musl 1.2.6's
`__signbit[f]` and `finite[f]` return those answers as 0 or 1. Use vstd's
`FloatBitsProperties`, not an ordering comparison with zero or a result
about a particular exponent expression. Bit-vector lemmas connect the
executing field decisions to those semantics for both precisions. H1
still covers the native representation transport, with no new premise or
FP arithmetic/control-state model.

Keep the native implementations. The controls flip the sign operand or
clear an exponent bit at the actual classifier call; the promised result
must fail. The existing `tests/math/smoke.c` and `tests/aarch64/math/probe.c`
exercise the on-target C results, including exceptional bit patterns.
Validate this theme with the combined result-A tip on both targets.
