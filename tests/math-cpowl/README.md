Native SysV cpowl with full binary80 complex logarithm and
multiplication, including private Annex G-style exceptional recovery.
No compiler runtime or host libc is linked. Only the final owned
cexpl deliberately narrows its input(s) to binary64, as pinned.
The x87 source follows pinned multiplication operation order; the
independent C recovery explains the exceptional algorithm, with quiet
FUCOMIP (not FCOMIP) used to match actual reference status.
ABI, x87 arithmetic and mode effects are tested only.

Four same-object native configurations agree on 240,000 raw rows.
A native negative restores signaling ordered compares and changes only
invalid status. The held-out ideal diagnostic finds 35 finite/nonfinite
differences among 621 components and very large finite encoding
differences. In particular, base 2^2000 with exponent 1/2 stays finite
(full-width base survives until log); base 2^1000 with exponent 2
overflows even though the ideal extended result 2^2000 is finite.
No correctly rounded or full binary80 complex exponential claim.
