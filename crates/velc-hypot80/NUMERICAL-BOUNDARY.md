# Binary80 hypotl and cabsl on Linux x86-64

`hypotl` implements the pinned musl 1.2.6 compensated square algorithm with
binary80 x87 arithmetic. Ordered x87 arithmetic matches the tested pinned
compiler build without first converting the operands to binary64. It invokes
the owned `sqrtl` and classifies x87-stored exceptional values with the owned
`__fpclassifyl`. `cabsl` is a distinct ABI symbol with a direct native tail
jump to this same owner, as in the pinned reference; its complex argument
uses two consecutive binary80 stack slots.

The actual Rust dispatch masks the sign, ranks the two exponent words, and
proves the exact order, exceptional route, power-gap shortcut, and scaling
cutoffs under Verus. For the square route the proof establishes the
representation-level bound for the exponent `e` of either
canonical nonzero operand after integral power scaling:
`-16382 <= 2*e <= 2*e+1 <= 16383`. This covers the primary square magnitudes
including normalization of canonical subnormals. The assertion is not an
x87 execution or rounding theorem: the hardware arithmetic and status, raw
stack transport, low terms of compensated squares, and the final sum, scale
and rounding remain trusted. Unsupported binary80 encodings are tested for
pinned parity, not given canonical numerical semantics.

The native differential covers all four rounding modes and all three x87
precision settings, with independently configured MXCSR and prior exceptions.
The independent mpmath diagnostic does not assert universal correct rounding.
At PC64 the sampled results differed from the ideal by at most one adjacent
encoding in all four directions. Lower precision has larger errors, notably
when compensated evaluation assumptions break; both the raw comparison and
the independent diagnostic retain that behavior.
