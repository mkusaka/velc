# 0192: Parse strptime's fixed time without recursive dispatch

**2027-01-01 · Adopted**

The step 122 ISO row spends time dispatching `%T` back through the generic
format parser for `%H:%M:%S`. Parse those fields directly in the existing
adapter, using the proved range reader and field selector. Keep the same
nesting limit, separator order and partial writes: a parsed field is
written even if its value or the next separator is invalid. Width and
`+` modifiers still have no effect on `%T`. No contracts or trust changed.

A trial replacing the generic accumulator just for bounded fields did not
improve ISO reliably (53196455636), and its proof did not establish the
zero-digit postcondition (53196459884). It was dropped. The fixed-time
trial (53197191348) had no two-layout regressions in 12 rows per CPU.
Arm ISO was 105/108 to 72/72 ns against musl 70/77; x86-64 was 49/47 to
34/35 ns against musl 29/29. Linked text grew 560/644 bytes on Arm/x86-64;
linked data and bss were unchanged. The speedup is on the direct `%T`
path, not a change to the generic number reader or locale dispatch.
