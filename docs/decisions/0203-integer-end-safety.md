# 0203: Prove the stored integer end pointer stays in the input loan

**2027-01-01 · Adopted**

The refreshed step-124 ranking gives `convert` twelve names and twenty-four
safety rows for seven executable lines. The higher-density shared pause
also reaches the reserved allocator; `sem::live` hands in a shared
invariant from C that the current proof cannot construct. This group takes
`convert`. Its initial version changes no public result proof or scanf path.

The step-125 merge retains the framed `convert`. For a valid base it
proves that the actual pointer passed to `ptr_mut_write` names the
scanner-selected initialized cell in the original loan, including the
terminator if selected. An invalid base selects the original pointer
without reading it. The non-null output is exactly one separate writable
`PointsTo` slot (I1); a null output takes no write permission. The framed
error path records the actual TLS store under A9; the successful path
leaves the write history unchanged.

The x86-64 trial on the earlier step-124 tip accepted the clean body and
rejected both a larger output loan and an advanced pointer at the actual
address operand (53198729535). Both controls also failed for the intended
obligations on the repaired base, with native proof and Verus/rustc object
parity on each target (53200112232, 53200116925).

Against `c9110769`, all 112 AArch64 unit objects and 13 packaged paths
matched byte for byte; all 222 paths matched in each x86-64 default,
SSE2, AVX2 and direct profile. Assembly checks passed on both CPUs. The
native corpus matched musl across 423,945 return/end-pointer/errno
records per CPU (10,174,704 bytes including the trailer). The Arm run
used the same test cases with portable guard-page setup. Plain Cargo and
negative controls passed (53200121577, 53200126103).

All 24 safety rows still say `proven by Verus`. The framed result proof
also covers the numerical result, exact slot value and conditional errno
write. The old larger `Room` loan control now changes the destination
address passed to the one-slot `ptr_mut_write` without changing its
permission. The advanced-pointer control changes the computed value
passed to that same write while leaving the destination alone. Termination
credit is unchanged.
