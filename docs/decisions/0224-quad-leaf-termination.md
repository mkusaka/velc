# 0224: Bound the emitted AArch64 quad leaves

**2027-01-02 · Adopted**

Step-127 `d3f17f36` has 516 partial-termination rows with Kani-checked
results and none with results proved on emitted bytes. Reasons can share
rows: the native syscall alone appears in 244 Arm rows, cancellation
appears in 112 rows, and the x86-64 raw syscall appears in 108. Those
calls need an environment-return argument, not a loop annotation. The
only two of these rows with proved source safety are `rand`: lost or
spuriously failed weak CAS attempts are not bounded. The next available
one-body source safety group would gain two rows.

Take six quad rows whose result evidence is already in the Kani table.
The source map overapproximates the instantiations of the quad entry
macros and lists `lgamma` and loops that these six bodies do not execute.
Do not promote them by tightening the attribution. Instead, extract their
actual named, sized, relocation-free public bodies from both the archive
index and the linked DSO export. A checked prefix consists solely of
reviewed register operations that advance PC by four and preserve X30;
the last word is a return through X30. The remaining instruction count
is a finite bound. `creall`, `cimagl`, `__signbitl`, `conjl`, `fabsl` and
`copysignl` need at most 1, 2, 3, 4, 4 and 5 instructions, respectively,
including the return. A self-branch in place of the actual `cimagl` move
must be refused in either image, without executing it.

This is an AArch64 termination proof under V10, the actual loader/provider
binding and the normal C calling convention. There are no input pointers,
lengths, alias obligations or data-dependent back edges; all argument bit
patterns follow the same trace. It proves no numerical result or new
source-safety verdict and says nothing about the forwarding callees or
other quad entries. The instruction inventory was 53231368535; the prior
empty dispatch 53229994128 supplied no evidence. Run 53232319606 matched
the entire product against `d3f17f36` on both CPUs and every x86-64
profile. The actual archive/DSO bounds and self-loop refusals, assembly,
Arm math fixtures, map tests, Cargo and global negatives all passed.
Only these six Arm termination verdicts and their V10 disclosures change.
