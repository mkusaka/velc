# 0203: Prove the stored integer end pointer stays in the input loan

**2027-01-01 · Adopted**

The refreshed step-124 ranking gives `convert` twelve names and twenty-four
safety rows for seven executable lines. The higher-density shared pause
also reaches the reserved allocator; `sem::live` hands in a shared
invariant from C that the current proof cannot construct. This group takes
`convert` and changes no public result proof or scanf path.

Carry the scanner's input loan and bounded offset into the actual end-slot
store. The pointer calculated by `with_addr` must equal the pointer of the
selected initialized byte in the original loan; invalid bases select byte
zero. The optional output is still a single C-provided writable slot (I1),
and errno still goes through the existing A9 boundary. The error adapter
calls that interface safely without an extra unsafe call in `convert`.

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

Only the 24 safety rows move to `proven by Verus`; result and termination
verdicts are unchanged.
