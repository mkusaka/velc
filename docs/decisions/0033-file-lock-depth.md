# 0033: FILE lock recursion depth

**2026-12-31 · Adopted**

The Linux owner word is a 32-bit futex. The independent recursion count
was also 32 bits. After `UINT32_MAX` nested acquisitions, `flockfile` in
its owner spun waiting for that owner's count to go down. On the two
LP64 targets, musl 1.2.6's `long` count still increments at that depth.

Keep the futex word and memory orders; widen only the count. Keeping a
32-bit count would leave the same deadlock or lose acquisitions on
wraparound. Velc's blocking call still spins at `u64::MAX`; musl's try
call refuses at `LONG_MAX`, where its blocking call falls through and
re-registers the stream. Neither is an unbounded recursion mechanism.

Use the existing loom source adapter for a boundary regression. One
thread, with the lock already owned and its depth seeded at `UINT32_MAX`,
executes the shipped increment once. It must succeed and store
`UINT32_MAX + 1`. The old depth refusal makes the assertion fail. This
checks one boundary state, not contention, C entry ownership, or timing.
It avoids billions of acquisitions and adds no test code to the library.

The [pre-fix check](https://github.com/mkusaka/velc/actions/runs/52848333072)
uses the original count and the same boundary fixture. The fixed fixture
[passes](https://github.com/mkusaka/velc/actions/runs/52848562769), and the
stdio Verus and rustc objects [match](https://github.com/mkusaka/velc/actions/runs/52848549497)
on both CPUs.

[Paired base/head measurements](https://github.com/mkusaka/velc/actions/runs/52851233427)
used `benches/stdio-calls`: 12 rounds over three layouts, same C object,
noncontending lock path with a second thread asleep. Timings are sampled
median ns/call pooled across the three layouts, with two threads; each instruction delta is for one traced call, not a bound.

| target | `stdio.o` bytes | `getc` | `putc` | `fread/16` | extra instructions in each trace |
|---|---:|---:|---:|---:|---:|
| x86-64 | 206264 → 206512 | 4.70 → 4.78 | 4.67 → 4.90 | 16.19 → 16.71 | 4 |
| AArch64 | 180488 → 180656 | 19.11 → 18.51 | 19.76 → 19.72 | 31.95 → 31.77 | 2 |

The three entry symbol sizes did not change on either target. The wider
layout adds bytes to the lock helpers and to each static stream, and the
x86-64 medians rose in this run. No contention or performance parity
claim follows. Revisit the representation if deeper counted locking is
needed or if the lock-path cost becomes material in applications.
