# Verified actual compact binary80 denominator construction

> The callers named here are those of the time of writing. Since
> [record 0173](../../docs/decisions/0173-musl-floating-ring.md) default binary80
> text goes through the shared ring instead. The lemma about the shared integer
> operation is unchanged.

The retired compact compatibility plan admitted signed decimal scale from -315
through 240. The exact IEEE reader has its own [-240,240] gate.
The mantissa divider obtains the denominator
from the verified compact construction, initialized at one and
multiplied in the same 27-power chunks and leftover single powers.
For each admitted scale it proves the exact mathematical denominator
5^max(-scale,0), positivity and a canonical nonzero last active word.
The conservative three bits per power bound ensures a spare word in
the 16-word destination, and all unused backing words stay zero.

The shared radix append now accepts a full word multiplier instead
of only a small radix, keeping its exact carry/value/suffix theorem.
This enables the existing 5^27 chunk constant without duplicating
the mantissa accumulation logic. Positivity and numeric width prove
that no post-multiply trimming scan is required. The short decimal
denominator's premise of the compact quotient theorem is therefore
established by the actual code. Canonical compact numerator,
outer decimal lexical/clipping guarantees, the large workspace,
and the final floating rounding/machine state are separate.

The 864-record width gate covers both sides of the -315 scale boundary,
including fractional digits that shift the effective scale. The original
312-record binary80 gate covered 26/27/28, 53/54/55 and scales around
-240, plus both signs and four rounding modes. Prior and candidate
produce identical bytes in this gate. Omitting one denominator
factor of five in the old actual caller passed 174 proofs but changed
280 of these rows; the new proof rejects the equivalent fault.
Pinned 312 binary80, 5600 decimal and 17280 hex records agree in
static and same PIE, including the separate 16 KiB stack smoke.
