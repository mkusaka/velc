# Cross-check the executable lane scans

These seven velc-ffi helpers are already verified. Execute their Rust
bodies to independently check the bit operations Verus models. No
assembly, stubs or new verdict classes. The fixtures keep memory checks
and `uninit-checks` enabled; there is no explicit unwind limit.

| Target and bodies | Domain | Wrong bodies |
|---|---|---|
| AArch64 `first_byte`, `first_or_end`, `first_byte_from` | All u64 masks of 16 four-bit lanes and all candidate lanes. The last helper also takes every left offset 0–15 | Divide the zero count by 8 instead of 4 or fail to scale the initial shift by 4 |
| AArch64 `first_word`, `first_word_from` | All u64 masks of four 16-bit lanes, all candidate lanes, and offsets 0–3 on the latter | Divide by 32 instead of 16 or fail to scale the shift by 16 |
| x86-64 `first_byte`, `first_byte_from` | All u64 masks including high bits outside 16 one-bit lanes, all candidate lanes, and offsets 0–15 on the latter | Return 15 instead of 16 for zero, or mask out the last legitimate bit |

The projected result points to the first marked lane relative to the
start, or the end. Each assertion checks the range, the marked lane if
any and absence of earlier marks. Spec helper fingerprints bind what a
mark means. All expected inputs are by-value operands; no post-call
memory is used as an oracle. The code is loop-free, so adding function
or loop contracts would not lift a fixture bound.

The wider trial 52856678722 passed these checks on both CPUs (45 s for
13 AArch64 pairs, 23 s for 10 x86-64 pairs on four workers total). Replay
just the lane checks via manual `lanes` dispatch or `python3
verification/bounded/trusted/check.py --suite lanes` with pinned tools.
