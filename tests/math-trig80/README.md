# Native binary80 sinl, cosl and sincosl (Linux x86-64)

The pinned musl 1.2.6 target uses its native binary80 scalar algorithms,
not FSIN/FCOS or binary64 truncation. This owned port uses x87 only for
binary80 operations and ABI, and a Rust/SSE2 precision-2 Payne–Hanek
large reducer with 690 exact 24-bit data words. The medium correction
and binary80 polynomials use the ordered x87 instructions corresponding
to the pinned source. The GNU pair shares reduction, preserving signed
zeros and output alias ordering; no host libm or compiler runtime calls.

Verus checks actual small integer dispatch, radix inputs, cancellation
thresholds and convolution indices. `certificate.py` independently
validates the executable source table via Machin intervals and uses
exact floor sums over every canonical 64-bit significand plus the
permitted reduced-precision rollover endpoint. The 80 outward
candidates over 56 bins exhaust the possible first-stage integer scan
cancellation; none exhaust the retained four digits. The exact bound
also explains the executed retry limit of 8 and table index limit
of 689 (integer-convolution interpretation and x87 canonical chunk
model required). Negative controls shift the actual table indexing or
change a literal digit and require proof/certificate rejection.

The executable matrix compares 792,000 binary80 output/alias,
CW/MXCSR, x87 status and errno rows in all four static/same-PIE runs.
It covers the four rounding modes, three valid x87 precision settings,
distinct MXCSR modes, DAZ/FTZ, sticky invalid, signs/zeros/subnormals,
pseudo-denormals, sNaN/qNaN, narrow cancellation and large finite bins.
Unmodified pinned libc-test `sinl.c`/`cosl.c` pass silently in all four.
The independent mpmath 1.3.0 diagnostic uses 5,150 decimal digits with
dyadic quantization: `sinl` 223/300 exact, `cosl` 245/300 exact, and
maximum observed distance one encoding step for either. These are
held-out numerical diagnostics, not a global precision bound.
Unnormal operands (integer bit clear with nonzero finite exponent) and
unsupported all-ones encodings are not claimed bit/flag-compatible.
For an unnormal with an exponent field of 0x4019 or more musl reduces the
raw bits and gives a number; velc gives a NaN and invalid (`unnormal.c`).
No instruction looks at the integer bit for that: x87 makes the indefinite
integer of such an operand, and the reducer refuses it as a chunk. Neither IEEE hardware
arithmetic/fenv semantics nor unmasked traps are formally proved.

The shared x87 kernels keep their immutable rounded square and other
intermediates in registers instead of spilling/reloading exact
binary80 values. Arithmetic order and precision controls are unchanged.
On scalar return, popping intermediates **after** the final arithmetic
instruction can overwrite x87 C1, even though return bits and C99
exception bits are unchanged. The exact SysV assembly probe reads
FNSTSW before the C caller stores the scalar. It compares the same
792,000 rows in all four runtimes and verifies that moving cleanup
after the last rounded add changes C1 only.
