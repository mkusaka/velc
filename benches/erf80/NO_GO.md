# Separate tail scheduling experiment (not included in the runtime)

An experiment inlined the same x87 absolute-value operation and reused
the stack slot for consecutive native exp calls. It matched the frozen
runtime's results and immediate x87 status in 480,000 comparisons,
also preserving the pinned four-way numeric result gate. It did not
reduce tail erfcl time beyond observed A/A variation: paired medians
−1.4% against the first baseline and −0.36% against its duplicate, with
an interquartile range crossing zero. The shipped runtime is unchanged.
An untimed instrumented 4,096-operation tail sample executed 7,510 expl
and 3,755 fabsl calls. This identifies repeated work, not a measured
percentage of cycle cost.

The separate rejected experiment packet has SHA-256
`371ce0902b5211439de3b900937799e06039ffd12bcbc07766ff13622089142a`.
