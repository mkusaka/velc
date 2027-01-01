# Compact decimal binary80 under reduced x87 precision

> Historical for the default policy: since [record 0173](../../docs/decisions/0173-musl-floating-ring.md)
> default decimal text goes through the shared ring, and the compatibility
> stages described here are not reached. "Actual", "live" and "default" below
> mean the code before that record. The fixtures still compare the shipped
> result with musl.

For the musl-compatible compact decimal route, generally rounding a
preassembled exact integer quotient at PC=24 or PC=53 is not equivalent
to the reference. The reference first assembles the positive mantissa
in three radix-10^9 cells, under the ambient precision and rounding
directions, and only then applies the sign. Integral shortcuts use a
separate signed integer multiply and optional decimal multiply/divide.
The wrong ordering changes both values and the inexact flag.

The actual checked lexical walk has a reduced-PC specialization that
also produces the first nine significant digits and last nonzero
ordinal. The proof binds these to the consumed digit sequence, and
binds the integral shortcut predicate, its signed decimal scale
operation, factor and padded leading cell to those values. This is the
original lexical pass, not a reparse. Where there is no shortcut, the
checked three-cell splitter reconstructs the exact verified unsigned
quotient. Two hidden assembly helpers execute these typed operations
while leaving the control word untouched. Default PC=64 still uses the
proved direct compact image, and the separate IEEE policy does not
select this compatibility branch. Reserved PC and other conversion
routes retain their prior behavior.

These are operand and dispatch proofs, not hardware x87 operation or
full-parser proofs. All 480 focused cells match the pinned result
under all valid PC and rounding settings; the prior converter differs
in 112 PC24 and 46 PC53 cells. The held-out gate uses two fixed seeds
for 57,600 records from strtold, wcstold, sscanf and swscanf, including
a preset exception, C/C.UTF-8, and all valid PC/RC combinations.
Reference and candidate use the same source object in static builds
and one shared PIE. The new proof rejects corrupt radix order and
wrong signed scale operation.

The optional x87-pc64-bench.c/x87-pc64-bench.py control compares static
executables linked from the same C object. The script pins only its own
process and children and records interleaved A/A and A/B TSC timing. In
one run the candidate changes for short integer, short exponent, short
fraction, long compact and short wide inputs were respectively
-10.7%, +0.9%, -3.2%, +1.8%, +10.7%. Absolute A/A differences ranged
from 0.6% to 20.0%; the run does not establish a universal speedup or a
small-regression bound.
