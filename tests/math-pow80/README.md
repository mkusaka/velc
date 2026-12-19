Native x86-64 binary80 powl from the pinned Sun/OpenBSD Moshier
algorithm, using owned classification, scaling and floor only.
The checked-in x87 instructions derive reproducibly from the licensed
pinned source via the adjacent regeneration script, including both
private long-double Horner evaluators. There are no binary64 bridges.

An executable machine-checked partition of every signed exponent
reconstructs e = 32*scale - slot and bounds the actual antilog array
index 0..32. The generated x87 code calls that exact Rust operation.
Arithmetic approximation, exception handling, the SysV ABI and other
assembly control are tested, not proved. The 480,000-row same-object
four-way test exercises masked modes PC24/53/64, directed rounding,
finite extremes and special encodings. Pinned original powl.c is
silent across all four. Independent 180-digit PC64 diagnostic on
634 selected positive-base finite inputs finds up to 40 encoding
steps (nearest) and 355 (directed). Numeric compatibility is not
a universal error guarantee or an unmasked-trap equivalence claim.
