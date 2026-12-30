# FILE lock recursion depth

The Linux owner word is a 32-bit futex. The independent recursion count
was also 32 bits. After `UINT32_MAX` nested acquisitions, `flockfile` in
its owner spun waiting for that owner's count to go down. On the two
LP64 targets, musl 1.2.6's `long` count still increments at that depth.

Keep the futex word and memory orders; widen only the count. Keeping a
32-bit count would leave the same deadlock or lose acquisitions on
wraparound. A wide counter still has a finite limit: neither this fix nor
its test claims progress at `u64::MAX` or proves arbitrary recursion.

Use the existing loom source adapter for a boundary regression. One
thread, with the lock already owned and its depth seeded at `UINT32_MAX`,
executes the shipped increment once. It must succeed and store
`UINT32_MAX + 1`. The old depth refusal makes the assertion fail. This
checks one boundary state, not contention, C entry ownership, or timing.
It avoids billions of acquisitions and adds no test code to the library.

The [pre-fix check](https://github.com/mkusaka/velc/actions/runs/52848333072)
uses the original count and the same boundary fixture. Revisit the
representation if the implementation must support depths beyond the
native counter; use an actual contention proof for admission progress.
