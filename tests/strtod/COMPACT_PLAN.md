# Composed finite compact binary80 decimal plan

For the default compatibility policy, the actual at-most-100-unit
finite decimal route selects a single checked plan over the original
byte or wchar view. The plan recognizes the leading whitespace and
optional sign; uses the verified mantissa walker; and proves a signed,
maximal decimal exponent with magnitude capped at 2^32. An incomplete
exponent stays unconsumed for permissive parsing and fails in the
strict scanner, rather than fabricating an exponent. The actual
scale subtracts the proven fractional digit count.

Within the compact scale interval [-240,240] the plan constructs
canonical positive numerator and denominator (or returns signed zero),
derives their capacity and first-step quotient bounds, and computes the
exact normalized integer quotient and residual cell passed to the
unchanged x87 transport. The composition theorem refers directly to
the accepted source window's decimal digit value and signed exponent.
No projected read can take a machine bounds panic. Inf, NaN, hex,
out-of-scope decimals, and the alternate IEC route retain the previous
paths. This theorem does not cover raw C pointer validity, the bounded
large-decimal workspace, or the floating instruction/flag semantics.

The new paired fixture covers signed, incomplete and oversized
exponents, dispatch boundaries, and both input widths across all
four rounding modes. Its 128 records, the existing 704 width cases,
5600 decimal and 17280 hex records, and 26880 strict binary80
scanf records match the pinned reference in static and the same PIE.
Protected 16 KiB strict scan stacks pass. Prior and candidate
new-fixture bytes match. The old actual lost-negative-exponent mutant
passed 192 proofs but changed 32/128 native records. The new proof
rejects it and independently rejects dropping the fractional scale.
