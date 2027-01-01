# Verified compact decimal numerator for binary80

> The callers named here are those of the time of writing. Since
> [record 0173](../../docs/decisions/0173-musl-floating-ring.md) default binary80
> text goes through the shared ring instead. The lemma about the shared integer
> operation is unchanged.

The actual compact parser's decimal mantissa now uses one checked
walker over the existing byte or wchar input window (no translated
buffer). It reads only within the bounded view, consumes ASCII digits
and at most one decimal point, stops before the first non-member,
tracks the fractional digit count, and constructs the exact consumed
base-ten prefix despite ignored leading zeroes. It proves the result is
zero or positive and canonical as appropriate, with zero backing suffix
and integer value below 2^(4 * significant digit count).

The actual compact positive-scale stage validates the finite numerator
bounds before using the checked scaler. It preserves positivity and
canonical width, proves exact multiplication by 5^scale, and proves
there is no discarded carry. The bound uses 63 bits per 27-power block
and no more than three per leftover power; at most 100 digits and 240
powers fit the actual 16-word compact representation. The gate accepts
the proved lexical width when that stage is selected; if not admitted,
the existing general scaler remains in use. Negative/zero decimal
scale preserves the already constructed numerator.

Together with the existing checked denominator and staged quotient
this closes the bounded mantissa construction and arithmetic layer.
It does not prove the surrounding C-string provenance, sign/exponent
token and scale composition, general large-decimal fallback, or x87
machine rounding/flag behavior.

The native fixture covers both strtold and wcstold, both signs and all
four rounding modes, positive powers and inputs at and just beyond the
100-unit compact boundary. The width gate now checks 864 rows. All 704
rows of the original fixture matched the prior and pinned results in
static and same-PIE comparisons. The decimal (5600) and hex (17280) matrices and separate
16 KiB binary80 stack guard still pass. An actual old digit accumulation
mutation passed 178 proofs but changed 664 of the original 704 rows; the new
mantissa proof rejects it and rejects an omitted positive scale factor.
