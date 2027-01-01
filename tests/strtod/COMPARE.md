# Active-limb numeric comparison

> The callers named here are those of the time of writing. Since
> [record 0173](../../docs/decisions/0173-musl-floating-ring.md) default binary80
> text goes through the shared ring instead. The lemma about the shared integer
> operation is unchanged.

The live Big comparator now proves that it returns exactly -1, 0 or 1
according to the numeric values of the two bounded little-endian active
prefixes. Equal-width comparison removes equal high words from the
proof without changing the original difference. Unequal widths first
remove redundant top zeroes, then compare normalized lengths using
the radix bound. Unused backing words do not affect either value.
Callers must keep each length within its actual array, not necessarily
normalize it. Quotient selection and x87 midpoint distances use this
helper, but correctness of their full shift/division/rounding
composition is not established here.

Returning equality after the first equal high limb verified in the old
version and produced 120 differences in the 5,600-row decimal runtime
gate. The new proof rejects that mutation. The unmodified 5,600-row
decimal and 17,280-row hexadecimal matrices matched the pinned runtime
in static and same PIE checks, and the binary80 16 KiB guarded stack
test passed with the same C object in both static executables and with
both interpreters driving one PIE.
