# Exact compact binary80 decimal quotient and residual staging

> The callers named here are those of the time of writing. Since
> [record 0173](../../docs/decisions/0173-musl-floating-ring.md) default binary80
> text goes through the shared ring instead. The lemma about the shared integer
> operation is unchanged.

The executed Big ratio exponent, shared by binary32/64 and binary80,
now establishes 2^floor <= A/D < 2^(floor+1) for positive canonical
operands. Bit lengths and the checked finite-array alignment prove the
crossing comparison in either direction, including a negative floor.

Before record 0173 the compact binary80 default decimal policy consumed
the checked helper before constructing its x87 stage. With positive
canonical input operands and a spare denominator limb, normalizing
the ratio by 2^(63-floor) guarantees a quotient fit: the normalized
ratio is in [2^63, 2^64). The same theorem proves both normalization
alignments and doubling the remainder fit the backing arrays. It
therefore proves the actual quotient as floor(A'/D') and the staged
cell: empty exact remainder, less than half, exact half, or above
half (with sticky separating exact from inexact half).

The parser and power-of-five construction are not yet shown to
establish every compact input premise. The full-source large decimal
workspace, alternate IEC rounding route, x87 assembly, hardware flags,
and complete C behavior are not claimed by these lemmas.

The width fixture at the time of this change had 224 records covering both
signs and four rounding modes, including exact-half and adjacent decimal
cases. The current `width-check.sh` requires 864 records. Prior,
candidate and pinned outputs match. The existing 5600 decimal and
17280 hex gates and 16 KiB guarded stacks pass with static reference and
candidate and the same PIE. A one-bit shorter normalization in the
old actual binary80 caller still verified (150/0) and changed all
224 width records. The new proofs reject it and an independent
false equality-as-deficiency error in the shared ratio comparison.
