# Cross-check the executing lane, class and floating-bit helpers

Verus already checks these decisions. Kani executes the same Rust bodies,
including the integer operations that Verus models through library specs.
This trial does not add proof credit or change the code that ships.

- AArch64 and x86-64 lane scans: all `u64` masks, all ignored-lane counts
  in range and every candidate lane. Check the first marked lane or the end,
  with no earlier mark. Controls change a mask, shift, divisor or empty result.
- Allocator class routing: every `usize` request, including zero, 4096 and
  above 4096. Check the smallest fitting class. Bank indexing checks every
  pair of valid indices for counts 32 and 128. Hint packing checks arbitrary
  previous words and every bank below 128. Controls misroute the top class,
  miss an exact wrap, and lose a set contention mark.
- Complex floating bits: every encoded input to the binary32/binary64
  projection and sign-flip helpers, and every significand and exponent word
  of the extended projection. Check integer encodings, not hardware status,
  NaN transport through registers, or floating-point arithmetic. Controls
  alter a payload bit or take the wrong sign under projection.

There is no size or unwind bound beyond the operand types and the named
ranges. The lane and class spec helpers are bound by text. In run
52856678722 all 13 AArch64 and 10 x86-64 originals and their named controls
passed. Four-worker wall time was 45 s AArch64 and 23 s x86-64. Keep this
as a separate sweep so it need not share the default memory-check budget.
