# 0041: Keep the FILE futex word first

**2026-12-31 · Adopted**

Widening the private FILE recursion count let the compiler reorder the
fields: the 64-bit count moved to offset zero and the owner futex to
byte eight. The address calculation, not the width of the count loads,
added work to the automatic lock path.

In x86-64 disassembly, `__velc_stream_enter` kept the stream base in a
separate register and used LEA for the futex. The traced path paid a move,
an LEA and an extra push/pop pair. The untraced wake branch in `leave`
added eight to the syscall pointer. On AArch64, `enter` materialized a
new address before LDAXR and `leave` added eight before LDXR. The latter
two adds accounted for both extra traced instructions.

Use C field order for this private type and assert the owner offset.
Removing the representation attribute was refused by that assertion
in an isolated compiler check on the same declaration. The count stays
64 bits and atomic orders and Verus proof obligations are unchanged.
The layout still takes 16 bytes; narrowing the count would reintroduce
the recursion defect.

[Disassembly and paired benchmarks](https://github.com/mkusaka/velc/actions/runs/52852280450)
use the same C object across three builds, 12 rounds and three layouts.
An idle second thread forces the noncontending lock path. Column order is
original 32-bit depth / reordered wide depth / owner-first wide depth.

| target | `stdio.o` bytes | `getc` ns | `putc` ns | `fread/16` ns |
|---|---:|---:|---:|---:|
| x86-64 | 206264 / 206512 / 206416 | 6.25 / 6.36 / 6.29 | 6.10 / 6.34 / 6.38 | 23.37 / 23.87 / 23.35 |
| AArch64 | 180488 / 180656 / 180616 | 19.23 / 18.29 / 18.72 | 19.57 / 19.57 / 19.38 | 32.02 / 31.42 / 31.37 |

All three single-call traces regained the original instruction count on
both CPUs. Timing effects vary by operation and are not a speed guarantee.
Keep owner-first layout while it removes address setup; revisit if the
compiler's lowering changes. See the
[stdio proofs](https://github.com/mkusaka/velc/actions/runs/52852287308) and
[depth and interleaving regressions](https://github.com/mkusaka/velc/actions/runs/52852832213).
