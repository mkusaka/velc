# Floating text conversion on Linux x86-64

`strtof`, `strtod`, and their wide, locale and scanner callers use the
pinned musl policy by default. Decimal conversion keeps its bounded
integer and rational paths. Hexadecimal items use one bounded lexical
reader and the native musl 1.2.6 x87 operation order for binary32,
binary64 and binary80. This includes the destination store, not just an
extended result narrowed by an unrelated operation. Comparisons use the
original hexadecimal input, result bits, consumed positions, `errno`
and flags without normalizing M27, M105 or M106 on x86-64. The decimal
M107 rule is separate. AArch64 retains its software binary128 policy and
the corresponding test normalizations in `hex-once.h`.

The separately built `--cfg velc_fp_exact_ieee` object keeps rational
rounding. Link it explicitly for exact-IEEE tests; it is not evidence
for default musl compatibility. Neither build claims arbitrary locale
radices or NaN payload preservation.

## Reproduce

After bootstrapping the pinned toolchain and reference, run `make
strtod-parity`. `portable-check.sh` links one compiled C caller with musl,
the default build and the exact-IEEE object. `VELC_FP_IN_ARCHIVE=1`
checks the shipped archive and confirms its conversion object matches
the separately verified one. `compare.py` checks default observations;
`oracle.py` checks exact finite results with rational arithmetic, not
`errno` or hardware traps. The build compares ordinary Rust and Verus
objects and tests both the primary and held-out corpora.

`cut-check.sh` compares finite hexadecimal inputs near word and rounding
boundaries. `early-hex80.sh` covers early ranges; `hex-range-traps.sh`
checks status and trap order at the caller's precision, rounding mode
and masks. The native checks use static links and the same PIE under the
two runtime providers. Keep generated data and objects in scratch output.

## Proof boundary

The default hex reader checks bounded progress, per-digit accumulation,
slot positioning and exponent arithmetic. It does not use the rational
exact-quotient theorem for hex. H10 (`FP80-HEX-X87`) names the native
result/effect premise; it is not derived from those integer checks or
from the binary80 decimal ring. [CUT.md](CUT.md) separates the two paths.
The text pointer and locale ABI, complete lexer composition, arbitrary
large decimal refinement and native exception delivery remain outside
the checked contracts.
