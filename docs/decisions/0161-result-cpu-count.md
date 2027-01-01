# 0161: Prove the CPU_COUNT_S population count

**2027-01-01 · Adopted**

musl 1.2.6's `__sched_cpucount` counts each set bit in each of the supplied
bytes, including a partial final word, then returns a C `int`. It does not
consult the kernel. The mathematical prefix sum is unbounded; only the
public result is narrowed to the signed low 32 bits on the supported
ABIs. Show that the shipped wrapping loop has the same residue. A zero
size returns zero and does not borrow or read the pointer.

Retain the native loop and caller's initialized readable loan. The
wrong version flips one bit in the actual byte-count operand; the
assertion linking the live count to the original byte must reject it.
`tests/sched-native/smoke.c` checks all single-byte values, cumulative
prefix sizes and zero size including null. Validate this theme with the
combined result-A tip on both targets.
