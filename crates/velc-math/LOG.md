# Scalar binary64 log (native Linux x86-64)

This Rust kernel and its 128-entry constants are translated from the 2018 Arm MIT scalar log in musl v1.2.6, commit 9fa28ece75d8a2191de7c5bb53bed224c5947417. See LICENSE-LOG-MIT. No C or Rust libm is linked. The non-FMA target matches the pinned x86-64 baseline. Generate table.rs offline with python3 gen_table.py PINNED_MUSL_CHECKOUT; toolchain code and normal builds do not require this source.

Verus proves executable classifications and range reduction, including the normalized bit pattern, table bucket and signed exponent bias. Polynomial accuracy, raw SSE2 exceptions, compiler semantics and foreign callers are not proved. Scaling subnormals uses an explicit instruction; allowing speculation incorrectly raised overflow for maximum finite inputs during differential development. No unmasked trap or global correct-rounding claim.

267,744 paired outcomes on real matched C input objects, both direct static and owner-checked DSO, compare all result bits, sticky MXCSR/x87 state and errno. The separate 150-decimal-digit diagnostic on 5,183 positive inputs includes every table boundary and seeded random exponents, and found up to one representable-value difference; see log-source/sampled-error.json for mode counts. These are finite observations only.
