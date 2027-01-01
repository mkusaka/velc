The masked PC24/53 compatibility route now covers e = −16446 and
−16445 in the nonzero-residual short-input workspace. The existing
scale e−63 is −16509 or −16508. Effective precision is respectively
zero or one, as in the pinned initialization. Exact positive divisor
images encode 2^64 or 2^63 using an explicit normalized binary80 J bit
and exponent 16383+chop, rather than a signed-integer cast. The verified
signed bias is 2^(63+chop). Hardware FPREM/subtraction on the actual
three-cell signed rounded seed feeds the existing tail, carry and
native scaling stage. No control writes, flag synthesis, or forced
minimum-unit/zero outputs. The gate is disjoint from the old routes.

The 320 retained-digit and 4096 consumed-unit caps remain. Exact half,
one, one-and-a-half, and two minimum-subnormal values need over 11,000
significant decimal digits; the paired fixture constructs them exactly
at test time and locks them to the old route. Distinct finite decimal
values immediately below and above exercise the admitted bands. Also
excluded: lower exponents aside from the adjacent case below, hex, unmasked, PC64, and exact-IEEE. Hardware
execution and workspace refinement are trust boundaries.

Run `s65-floor.sh NATIVE_CORE [PRIOR_CORE [MUSL_LIB]]`. The old floor-stage
mutations were retired when the shared ring superseded the stage. The
optional prior core locks every excluded result rather
than counting it as pinned parity. The exact cutoff on both sides is
tested with independently rational-bounded short decimal exclusions. All raw full matrices are streamed into temporary gzip
files. The guard replay uses separate read-only source guards and a
16 KiB pthread stack.


Adjacent exponent -16447 is now separately admitted: effective chop
saturates at 64 (exact positive divisor 2^64 and signed bias 2^127)
while raw scale stays -16510. The native carry code preserves the
below-boundary denormal treatment. That changes flags for some
originally mismatching results without forcing an underflow flag.
Lower exponents and all other initial exclusions stay outside this
extension. Sixteen read-only-input/16 KiB observations include both
newly admitted representatives and the previous boundary controls.
