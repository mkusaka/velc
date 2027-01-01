# Share exact ratios between x86 floating formats

**State:** first implementation step; not a parity or size claim.

In the step 111 native scanner links, x86-64 retains a binary32/64
numeric fallback and separate binary80 compact, bounded, hex and long
scanner routes. The checked limb division and exponent alignment in
the compact binary80 plan and the binary32/64 fallback compute the
same exact cuts with different array widths. AArch64 already shares a
format-selected scanner; leave its compiled path alone.

**Decision.** Pass caller-owned slices to the checked ratio and quotient
operations. Keep the original workspace capacities, preserve the exact
quotient/remainder, normalized exponent, zero padding and untouched
suffix contracts, and call one shared implementation for each operation.
The short-operand division admission remains as before. Repoint the
ratio-deficiency negative control to the new operand spelling.

**Next step.** Give one general driver the precision and exponent range
as runtime values. Use the same exact cut for decimal and denominator-one
hexadecimal operands. Keep lexical end positions, the x87 precision and
exception policy, and the exact-IEEE policy at the appropriate edges.
The streamed decimal and scanner ring inputs need an exact representation
or a checked cut before their old paths can be removed. Do not conflate
binary80 hardware staging with a generic one-rounding binary result.

**Gates.** Native paired size and timing, same-object verification,
portable default and exact-IEEE inputs, held-out inputs, and the existing
limb controls. The frequent main paths may not lose more than five percent;
changed general paths must not become slower than musl. No linked growth
on AArch64. An outline of binary80 `reference80_cells` alone grew both
x86-64 scanner links by 25 bytes and regressed `%Lf` (53089637289); sharing
has to cross the array widths, not just outline one current caller.
