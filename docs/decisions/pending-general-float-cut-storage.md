# Stream the general floating cut rather than widening both operands

**Decision.** Do not replace the x86-64 decimal workspace with either
uniform large binary arrays or the ring replay trial. The next design
needs one cut driver with runtime precision and exponent limits, without
requiring that every operand have the same in-memory representation.

At the shipped binary80 limit, a retained decimal coefficient can have
18,405 digits. At decimal position −16,573 its scale is −34,978. The
coefficient and the denominator `5^34978` take 61,141 and 81,217 bits
respectively in the worst case. Merely storing the two in 64-bit limbs
takes 17,808 bytes before shift, remainder, stack and call overhead. That
is already larger than the guarded 16 KiB stack used by the existing
[binary80 controls](../../tests/strtod/S65_FLOOR.md).

A native diagnostic build reused the base-10^9 ring for the bounded
binary80 decimal source. It saved 4,250 linked text bytes per x86-64 scan,
but wide decimal `strtold` took 1.81 times musl and the 19-digit `strtod`
case took 1.0576 times main (53122004752). The trial also did not carry
forward the workspace's checked cuts or establish equality for the deep
discarded tail. Keep the existing implementation rather than trading
away those checks. The 337-byte shared slice ratio trial (53121478683)
is a useful control, not a replacement for the streamed comparator.

**Next experiment.** Pass a decimal digit view backed by a retained text
span or the scanner's existing ring to one exact comparison against a
dyadic threshold. The proposed result is the floor exponent, the integer
cut at the requested quantum, and exact/inexact/half order. Keep the
comparison callable at separate guard thresholds: the x87 binary32/64
cancellation window cannot be decided from a quarter-cell summary alone.
For hexadecimal input a dyadic threshold needs only word alignment and
a lower-bit test. Keep the existing final x87 staging, IEEE rounding and
entry-specific range and error reporting until equivalence is measured
and their proof obligations are discharged. The existing AArch64 path
must not get a second engine or grow.
