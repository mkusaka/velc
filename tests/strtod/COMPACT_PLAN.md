# Composed finite compact binary80 decimal plan

> Historical for the default policy: since [record 0173](../../docs/decisions/0173-musl-floating-ring.md)
> default decimal text goes through the shared ring, and the compatibility
> stages described here are not reached. "Actual", "live" and "default" below
> mean the code before that record. The fixtures still compare the shipped
> result with musl.

For the default compatibility policy, the actual at-most-100-unit
finite decimal route selects a single checked plan over the original
byte or wchar view. The plan recognizes the leading whitespace and
optional sign; uses the verified mantissa walker; and proves a signed,
maximal decimal exponent with magnitude capped at 2^32. An incomplete
exponent stays unconsumed for permissive parsing and fails in the
strict scanner, rather than fabricating an exponent. The actual
scale subtracts the proven fractional digit count.

Within the compatibility scale interval [-315,240] the plan constructs
canonical positive numerator and denominator (or returns signed zero),
derives their capacity and first-step quotient bounds, and computes the
exact normalized integer quotient and residual cell passed to the
unchanged x87 transport. The lower limit is a parameter of the theorem:
-240 retains the original interval. At -315 the denominator needs at
most 946 bits, so the same exponent bound [-1265,1264] still holds.
When the normalized numerator has two words and the divisor fits in
32 bits and exceeds the high word, `divide_pair` uses two base-2^32
digits. Each remainder fits below the divisor, so the next dividend
fits in 64 bits. The other cases keep the aligned bit loop. Both paths
prove the same quotient and remainder. The composition theorem refers
directly to the accepted source window's decimal digit value and signed exponent.
No projected read can take a machine bounds panic. Inf, NaN and hex
use the bounded reader at every length under the compatibility policy.
Its 24 words cover the 300 retained hexadecimal digits. Decimal input
outside the plan still uses the original digit span and workspace. This theorem does not cover raw C pointer validity, the bounded
large-decimal workspace, or the floating instruction/flag semantics.

The paired fixture covers signed, incomplete and oversized
exponents, dispatch boundaries, and both input widths across all
four rounding modes. The shared non-decimal reader is exercised with
special values, incomplete hex input and a hex tail just above a tie at
99, 100 and 101 input units. Decimal cases outside the compact scale
range exercise full and partial nine-digit workspace cells with and
without a radix point. Longer inputs share a quotient estimate but lie
below, at and above a binary80 midpoint, with both signs. The workspace
checks each search bound against the full digit streams and falls back to
bisection in the 72-bit interval. For exact powers, `floor_order` proves
comparison to an integer cut given the floor and a nonzero-remainder bit;
it does not prove the digit comparison that supplies them. The gate compares
all 424 records, including exact and inexact inputs with equal floors and
powers of five on either side of the 32-bit divisor limit, against the
pinned reference in static links and the same PIE.

The original 128 records, 704 width cases, 5600 decimal and 17280 hex
records, and 26880 strict binary80 scanf records matched the reference.
Protected 16 KiB strict scan stacks passed. Prior and candidate
fixture bytes matched. The old actual lost-negative-exponent mutant
passed 192 proofs but changed 32/128 native records. The new proof
rejects it and independently rejects dropping the fractional scale.
